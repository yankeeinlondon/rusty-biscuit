---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-06-log-entries-leftovers/spec.md"
plan: "darkmatter/fixes/2026-12-06-log-entries-leftovers/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
decisions-for-review:
    - |-
        Left `claudine/cli/tests/l1/initialize_state_matrix.rs` as the earlier event-templates fix already restructured it, instead of renaming its tests to the plan's `old_present`/`new_present`, `assigned_at_launch`, `skipped_branch_refuses`, and `taken_branch_launches`. The plan's own refresh note says the file is already split the way that rule asks: each test is one dry and one live run in separate fixtures, the eight assigned cases are one test each with a guard, the two branch checks are separate tests, and no thread fan-out remains. Only the names differ.
        Alternative: rename the modules and tests to the plan's names. That is pure churn. It also breaks continuity with the timings recorded under the current names, which the dependency's reviews counted as two attempts already spent.
        To redo: a mechanical rename in that file, plus updating the Windows sample filter `initialize_state_matrix::inline_file_after_a_set::`, which matches either naming.
    - |-
        Treated the `dry_run_body_mode` split (two historical cases, each into two single-run tests) as the one repair the plan assigns to those cases, not as a third attempt on the shared per-process cost of `claudine` that the dependency's reviews list as exhausted. The split removes duplicated work inside one test (two independent runs, and for the container case a rewrite of five files between them); it does not touch per-process cost. The plan and spec left this open.
        Alternative: count it as a third attempt and leave the cases unsplit. They would stay near 5 s under load on Windows (5.01 s and 5.65 s before).
        To redo: rejoin the two pairs of tests; the shared helpers `assert_admission_report` and `container_selection` can stay.
    - |-
        In `darkmatter/cli/tests/l1/supplied_section_recovery.rs`, the empty-`--set` control that every recovery row used to run is now one test per route and key, named `{key}_empty_set_supplies_nothing`, in its own fixture. The plan asked for "a single named empty-`--set` control per route and section" and did not name it. Before, the control ran after the row's own runs in the same fixture, but it never read anything those runs left behind, so moving it changes no input. The old comment said the empty list "clears" the supplied value, but the control never combined the two flags, so the new comment says what it proves: an empty list supplies no section.
        Alternative: keep it in the `--set` row only, which saves the same launches but ties the control to one setter's test.
        To redo: move the body of `cleared_by_empty_set` back into `recovered_once`.
    - |-
        The missing-hyperlink check asserts that the recovered document contains `[x](gone.md)`. The plan said the allowed run keeps "the label and `./gone.md` target", but composition writes the kept link without its `./` prefix (it was already doing so before this work; the old test only checked `[Guide](`). The test pins the real output.
        Alternative: assert only the label and the file name separately, which would also pass if the prefix came back. Or treat the dropped `./` as a defect and keep it in composition, which is a behavior change outside this fix's scope.
        To redo: change the `kept` argument in `compose_missing_target_recovery::an_absent_link_target_recovers_under_its_allowance`.
    - |-
        Added a positive launch control to the provider-conflict test: for the live `compose --model` case, the same prompt and flag without the conflicting setter must launch the fake Goose provider once. The plan only asked to make Goose the prompt's agent "so it is launchable", and relied on the absent launch marker. Without a run that does launch, "no marker" cannot tell a refused conflict from a fixture that could never launch at all. It costs one extra process in one of the twelve cases.
        Alternative: no control, as planned (one fewer process), or a control in every live case (five more processes).
        To redo: delete the `#[cfg(feature = "test-fixtures")]` block at the end of `restored_events::selection_conflict_uses_the_active_entry`.
    - |-
        Timed the 70 Windows cases at 5-10 s alone in three batched runs, one per package, with `just cross-check <package> --os windows --test-threads 1 <names...>`. The plan said one `just cross-check <package> --os windows <full-test-name>` per case. With one thread the rig runs the named tests one after another and nothing else, so each PASS time is that test alone. Each run executed exactly its named tests (3, 50, and 17). The OS skill documents this method for the same purpose.
        I also counted every Windows package-run figure as a loaded-host result, because a full nextest package run keeps all 12 processors busy. Rig CPU samples confirm it only for the claudine-cli leg (93-99 %); the sampler failed during the darkmatter and darkmatter-lsp legs.
        Alternative: 70 separate cross-check runs. Each bundles, checks out, and starts a fresh nextest, which takes roughly 1-2 minutes of overhead and would make the measurement a few hours instead of about 7 minutes. The answer would be the same unless running in a batch hides some per-test interference.
        To redo: rerun any case from the ledger in `## Phase 3` on its own. Every case had at least 0.3 s of margin under 5 s (slowest 4.669 s).
source_files_during_phase_1:
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/cli/tests/l1/compose_after_initialize.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
docs_updated_during_phase_1:
    - biscuit-terminal/docs/components/index.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
    - darkmatter-lsp
    - darkmatter-cli
    - claudine-cli
    - biscuit-terminal
    - darkmatter
source_files_during_phase_2:
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/user_event_timestamps.rs
    - darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
    - darkmatter/cli/tests/l1/schema_validate.rs
    - darkmatter/cli/tests/l1/ordinary_warning_events.rs
    - darkmatter/lib/src/markdown/compose/tests/icmp.rs
    - claudine/cli/tests/l1/restored_events.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3: []
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source-code:
    - darkmatter/dmls/tests/l1/claudine_schema_discovery.rs
    - darkmatter/cli/tests/l1/compose_after_initialize.rs
    - darkmatter/cli/tests/l1/supplied_section_recovery.rs
    - claudine/cli/tests/l1/dry_run_body_mode.rs
    - darkmatter/cli/tests/l1/user_event_occurrences.rs
    - darkmatter/cli/tests/l1/user_event_timestamps.rs
    - darkmatter/cli/tests/l1/compose_missing_target_recovery.rs
    - darkmatter/cli/tests/l1/schema_validate.rs
    - darkmatter/cli/tests/l1/ordinary_warning_events.rs
    - darkmatter/lib/src/markdown/compose/tests/icmp.rs
    - claudine/cli/tests/l1/restored_events.rs
documentation:
    - biscuit-terminal/docs/components/index.md
completed-phase: 3
implemented: true
---
---

# Implementation Log for 2026-12-06-log-entries-leftovers (3 phases)

## Phase 1

- Started 2026-12-10 on `feat/fix-sequence` at `f151887e0`. Host: Linux, 16 cores, load average 1.38 at start.

### Wave 1: source changes

**DMLS bundle staging** (`darkmatter/dmls/tests/l1/claudine_schema_discovery.rs`)

- `Fixture::new` and `Fixture::with_sequence_states` remain the entry points. Both now go through one installer, `Fixture::install(workspace, states, fresh)`. It writes the private repository skeleton, `.darkmatter.yaml`, and home, and then either copies a prepared bundle into `repo/.claudine` with `std::fs::copy` (no hard links) or, for `Fixture::install_fresh`, writes the bundle straight there.
- Bundle construction moved out of the installer into `claudine_bundle(states)`, `sequence_states_descriptor(states)`, `bundle_files(states)` (from `Bundle::files_with_manifest`, with the format 4 descriptor appended to the manifest before it is written), and `write_bundle(dir, states)`. The manifest is now written once; before, format 4 wrote it twice.
- `prepared_bundle(states)` publishes each format under `<test exe dir>/dmls-claudine-bundle-fixtures/<16-hex key>`. `bundle_key` is `biscuit_hash::xx_hash_bytes` over a length-prefixed encoding of `STAGING_LAYOUT_VERSION`, host, version, format, lifecycle path, every `BUNDLE` name and text in order, and the format 4 descriptor text. The descriptor text is the same string used for keying and writing. The publication sequence:
    1. Return the directory if it already exists.
    2. Otherwise open `<key>.lock` (read/write, create, no truncate) and take `File::lock`.
    3. Check again.
    4. Build in `tempfile::tempdir_in(parent)`, then rename the directory into place.
    Old keys are never removed; build-artifact cleanup removes them.
- `install_fresh` is used by `a_misspelled_long_form_key_is_reported_under_start_without_a_schema_pointer` and `the_effective_schema_in_the_repository_is_the_registered_bundle`. Every other caller (discovery, key parity, editor parity, task guards, registered error codes, edit actions, lifecycle host profile, schema reference sessions, schema roots parity, current member diagnostics) gets the shared preparation through `Fixture::new` / `with_sequence_states`. The server still loads, verifies, and watches the private copy: `HostPreparation::run` and the per-session registration load are unchanged, so the remaining per-test cost is the session's own registration load plus copying 24 files.
- The `include_str!` inputs of `BUNDLE` and `dmls_has_no_claudine_dependency` are unchanged.
- New regression case `claudine_schema_discovery::a_prepared_bundle_is_complete_shared_and_copied_privately` checks three things:
    - a repeat selects the same directory, and every staged file matches `bundle_files` byte for byte
    - the two formats get different keys and directories, and the descriptor is present only in format 4
    - editing `composition.yaml` in one fixture leaves a second fixture's copy and the shared directory intact
- Cold publication race: the cache directory was deleted, then the 58-test discovery + key-parity slice ran with both formats in parallel. All passed, leaving exactly two complete key directories (24 files each) and two lock files, with no stray temporary directories.

**Claudine process cases**

- `initialize_state_matrix.rs` was already split by the dependency: `matrix!` gives one module per row with `with_the_old_file` / `with_the_new_file`, each test is one dry and one live run in independent fixtures (2 launches), `an_assigned_value_is_judged_at_launch::*` is one test per case with the `every_case_has_exactly_one_test` guard (2 launches each), the branch pair is already two tests (1 launch each), and no `std::thread::scope` remains. Unchanged; see `decisions-for-review`. Counts: matrix 54 rows × 2 tests × 2 launches = 216; assigned 8 × 2 = 16; branch tests 2 × 1; standalone control 1.
- `dry_run_body_mode.rs`, `rejected_standalone_task_group_does_not_register`: before, one test with one live and one dry `--json` run (2 launches). After, `rejected_standalone_task_group_live_refuses` (1 live launch) and `rejected_standalone_task_group_dry_does_not_register` (1 dry launch), sharing the fixture helper `rejected_standalone_task_group`.
    - The live test keeps `assert_primary_code`: exit 1, the finalize cause `sequence/invalid-type sequence correctable author`, the message containing `max_parallel`, and no launch marker.
    - The dry test uses the new `assert_admission_report`, which is the dry half of `registration_admission_coded` and is now shared with it. It checks exit 2, no launches directory, the registrations (no `child.md` write-back, one `second.md` with trail `second`), the refusal row's trail `enclosing` → `register.yaml`, and the `property` ending in `max_parallel` from `register.yaml`, all from one parsed report.
- `selection_data_on_containers_points_to_the_child_prompt`: before, one test with two dry runs and a rewrite of five files between them (2 launches). After, a `container_selection(name, keys, overlay)` builder stages each final file set directly:
    - `selection_data_on_containers_points_to_the_child_prompt` (exit 1, 12 `parameters/invalid-value` rows, trails and remedies as before)
    - `selection_data_in_child_prompt_overrides_is_accepted` (exit 0, no selection-data row)
    Each test is 1 launch.
- `assert_collision_guidance` and its hyphen-joined line-wrap handling are untouched.

**Darkmatter process cases**

- `compose_after_initialize.rs`: `mutation_rows!` now generates `{mutation}_old_present` and `{mutation}_new_present` for every construct. `every_mutation_has_a_generated_test_for_every_construct` still compares each construct's `ROWS` with `MUTATIONS`; every row generates both file states. Before: 24 tests × 4 launches (two file states × default and allowed) = 96. After: 48 tests × 2 launches = 96. The default and allowed runs keep separate fixtures, and the assertions are unchanged. The original matrix dimensions are preserved: 6 mutations × 4 constructs × 2 file states × 2 allowances.
- `supplied_section_recovery.rs`:
    - **Recovery rows** (`recovery_tests!`, modules `ordinary_supplied_section_recovery_is_one_row` and `lifecycle_supplied_section_recovery_is_one_row`) keep `{key}_{state|set}`. Each row keeps its JSON and plain runs, and `--state` rows keep the existing-target control. The empty-`--set` control, whose arguments were identical in both setter rows, is now one test per route and key: `{key}_empty_set_supplies_nothing`. Launches per route went from (4 + 3) × 2 = 14 to (3 + 2) × 2 + 2 = 12, or 28 → 24 overall. The inline comment that described the hoisted control was rewritten to match.
    - **Denial rows** (`denial_tests!`, modules `ordinary_denial_keeps_one_supplied_section_row` and `lifecycle_denial_keeps_one_supplied_section_row`) are now split by stop cause, `{key}_{flag}_{empty_body|child_failure}`, driven by the new `STOP_CAUSES` table. Each test keeps its allowed positive control and its denied JSON and plain runs. Before: 8 tests × 6 launches = 48. After: 16 tests × 3 = 48.
    - `every_key_and_flag_has_a_generated_test` now checks the recovery rows against `KEYS × FLAGS`, the empty-set controls against `KEYS`, and the denial rows against `KEYS × FLAGS × STOP_CAUSES`.
- For both modules, this pass is the second and last attempt.

**Component index introduction** (`biscuit-terminal/docs/components/index.md`)

- The introduction was replaced. It names `TerminalRenderable` and links its source as `biscuit-terminal/lib/src/components/renderable.rs`. It describes `render`, `render_optimistic`, and `display`, then layout (margins, padding, width and maximum width, alignment, wrapping) and style (colors, borders, text styling), with a per-target table covering Terminal, Browser, and Markdown, an example, and a link to `renderable/docs/layout-and-style.md` for target limits (the color-depth fallback and the Browser alignment rule for a capped box).
- Drift fixed: the old introduction named a `fallback_render()` method that the trait no longer has, called the trait `Renderable`, and linked `../../../renderable/features/2026-06-30-style-everywhere/matrix.md`. That feature matrix is left in place as the historical record.
- Rendered check, from the repository root:
  `set -o pipefail; md compose biscuit-terminal/docs/components/index.md --output markdown | md render - --output html` exited 0. The anchors are `<a href="biscuit-terminal/lib/src/components/renderable.rs"><code>TerminalRenderable</code></a>` and `<a href="renderable/docs/layout-and-style.md">Renderable layout and style guide</a>`, and both files exist. The introduction has no feature reference and no `../` climb. The component table still has 19 rows, and the diagram sentence is unchanged; its `../../../biscuit-visualized/...` links fall outside this edit's scope.

### Wave 2: focused checks

- `just test-slice 'package(darkmatter-lsp) & (test(/^claudine_schema_discovery::/) | test(/^claudine_schema_key_parity::/))'`: 58 passed, warm and cold. Slowest 2.75 s (`claudine_schema_key_parity::a_group_schema_cannot_declare_closed_group_keys`). `the_effective_schema_in_the_repository_is_the_registered_bundle` took 2.45 s, `a_misspelled_long_form_key_…` 2.03 s, and the new regression case 0.02 s.
- `just test-slice 'package(darkmatter-cli) & (test(/^compose_after_initialize::/) | test(/^supplied_section_recovery::/))'`: 115 passed. Slowest 0.71 s; `a_file_directive_…::set_old_present` 0.22 s and `set_new_present` 0.20 s.
- `just test-slice 'package(claudine-cli) & test(/^dry_run_body_mode::/)'`: 131 passed. The split cases took 2.24 s (live), 1.50 s (dry), 1.86 s (containers), and 1.86 s (overrides). Slowest in the module 3.15 s.
- `just test-slice 'package(claudine-cli) & test(/^initialize_state_matrix::/)'`: 120 passed, slowest 1.60 s. The live rows ran the fake Goose provider; launch-marker assertions passed in both directions.
- No test at or above 5 s in any slice. Host: 16 cores, load average 1–6 during the slices.

### Wave 2: native Windows timing samples (`build-win`)

Run from the root with `just cross-check <package> --os windows <fragments>`, one package after another, with no other leg running on the rig. Archive mode. Tested trees: `8cdc4b067…` (darkmatter-lsp) and `fdd0c9976…` (the two CLI packages). The source was identical in both; only this plan and log changed between them. Rig load was not sampled: each run executed only the named tests (3, 6, and 9) on an otherwise idle rig. Timings for split cases are **noncomparable** with the old aggregate tests. Each now does part of what one old test did.

| Package | Test | Windows now | Before (source) |
| --- | --- | --- | --- |
| darkmatter-lsp | `claudine_schema_key_parity::a_catalog_root_keeps_its_open_data` | 3.520 s | 3.35 s alone; package runs 5.0–9.1 s for the group (event-templates Phase 5 Linux table; Phase 4 Windows run: 59 DMLS tests ≥ 5 s, up to 8.49 s) |
| darkmatter-lsp | `claudine_schema_discovery::markdown_states_map_observation` | 3.579 s | 2.99 s alone (same record) |
| darkmatter-lsp | `claudine_schema_discovery::the_effective_schema_in_the_repository_is_the_registered_bundle` (fresh install) | 3.262 s | in the 5.0–9.1 s group; no isolated figure |
| claudine-cli | `initialize_state_matrix::inline_file_after_a_set::with_the_old_file` / `with_the_new_file` (unchanged) | 3.534 s / 2.931 s | part of the 20 slow `initialize_state_matrix` tests at 5.0–6.48 s (event-templates Phase 4, Windows) |
| claudine-cli | `dry_run_body_mode::rejected_standalone_task_group_live_refuses` | 4.102 s | old `…_does_not_register`: 5.01 s in package, 3.29 s alone (noncomparable) |
| claudine-cli | `dry_run_body_mode::rejected_standalone_task_group_dry_does_not_register` | 3.543 s | as above (noncomparable) |
| claudine-cli | `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | 4.315 s | 5.65 s in package, 3.49 s alone; WSL 5.071 s (noncomparable) |
| claudine-cli | `dry_run_body_mode::selection_data_in_child_prompt_overrides_is_accepted` | 4.053 s | new (noncomparable) |
| darkmatter-cli | `compose_after_initialize::a_file_directive_reads_the_post_initialize_target::set_old_present` / `set_new_present` | 1.702 s / 1.708 s | old `…::set` (both states): 5.009–5.482 s group before the dependency's attempt 1, Windows slowest 1.745 s after it (noncomparable) |
| darkmatter-cli | `supplied_section_recovery::ordinary_supplied_section_recovery_is_one_row::prologue_state` / `prologue_set` / `prologue_empty_set_supplies_nothing` | 1.811 s / 1.645 s / 1.408 s | 5.241–6.081 s group before attempt 1, 1.745 s slowest after (noncomparable) |
| darkmatter-cli | `supplied_section_recovery::lifecycle_denial_keeps_one_supplied_section_row::prologue_{state,set}_{empty_body,child_failure}` | 1.894 / 2.106 / 1.931 / 2.159 s | old `prologue_state`/`prologue_set` 5.1–5.3 s in package, 2.8 s in a four-test slice (noncomparable) |

No sampled test was missing; every fragment matched the expected tests. The `ordinary_supplied_section_recovery_is_one_row::prologue_` fragment also matched the new `prologue_empty_set_supplies_nothing`.

### Test scope brackets

- **Bracket 1.** I did not run `hug blast-radius`. Every change is to test code: three test modules, one test helper, and a doc, with no production symbol touched, so the brackets reduce to the changed modules and their direct users. Bracket 1 was the four focused slices listed above, plus a cold rerun of the DMLS slice. Modules in other files that reach the DMLS fixture through `Fixture::new` (editor parity, task guards, registered error codes, edit actions, lifecycle host profile, schema reference sessions, schema roots parity, current member diagnostics) were covered in bracket 2.
- **Bracket 2** (full packages, `just test --no-fail-fast` from each area; host 16 cores):
    - Darkmatter: 20,252 tests, 0 failed, none at or above 5.0 s. Package counts: darkmatter 14,382; darkmatter-cli 3,362; darkmatter-lsp 2,481; zed-dmls-cli 27. Took 2 m 28 s; load average 5.6 at the start and 21.5 at the end.
    - Claudine: 17,837 tests, 0 failed, none at or above 5.0 s. Package counts: claudine 8,221; claudine-cli 9,281; claudine-gen 254; claudine-contract 48; claudine-catalog-types 33. Took 11 m 36 s; load average 19–21.
- **Bracket 3** was skipped. No exported signature, type, diagnostic, CLI output, or template changed. The edits are confined to test targets (`tests/l1/*.rs`), and no test of a public surface needed a new expected value.
- `just lint` passed in `darkmatter/` and `claudine/` with no warnings. `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine` report 0 stranded tests; every new test name is L1, with no tier marker.
- Scope calculator, for the record (the gates ran regardless): `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gave `packages: [claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, test-toolkit, biscuit-terminal-cli]` and `change_class: package`. The working tree also holds other uncommitted work (claudine and darkmatter docs from `2026-12-07-yolo-approves-no-shell-command`), which adds packages beyond this phase.

### Cross-OS check

This phase needed one: the DMLS fixture now does new file-system work (a cross-process `File::lock`, a directory rename into place, and recursive copies). I ran `just cross-check <package> --os <os>` for `darkmatter-lsp`, `darkmatter-cli`, and `claudine-cli`, one process per OS, all on tested tree `819b237b6f1fdf08c5628d7f879f1b10e049b837`:

| OS (rig) | darkmatter-lsp | darkmatter-cli | claudine-cli |
| --- | --- | --- | --- |
| Windows (`build-win`) | 2,477 passed, 0 failed | 3,345 passed, 0 failed | 7,893 passed, 0 failed |
| WSL2 (`build-wsl`) | 2,481 passed, 0 failed | 3,366 passed, 0 failed | 9,295 passed, 0 failed |
| macOS (`bolt`) | 2,482 passed, 0 failed | 3,368 passed, 0 failed | 9,294 passed, 0 failed |

Slow tests (≥ 5 s in the package run):

- macOS: none in any of the three packages.
- Windows: darkmatter-lsp 47 (max 8.153 s), darkmatter-cli 11 (max 6.948 s), claudine-cli 639 (max 11.358 s).
- WSL2: darkmatter-lsp 34 (max 12.054 s), darkmatter-cli 8 (max 5.932 s), claudine-cli 705 (max 15.542 s).

**These Windows and WSL2 slow-test figures are noncomparable.** Following the phase instructions, I ran the three OS legs concurrently. `.claude/skills/os/build-hosts.md` records that a Windows leg and a WSL leg running at the same time slow each other severalfold. The 2026-12-07 measurement there: 1,431 and 1,907 slow `claudine-cli` tests overlapped, against 499 and none run one at a time. So these lists say nothing about the tests. The alone-measurements for the changed cases are the Wave 2 samples, all under 5 s. The overlapped run does show `claudine_schema_discovery` and `dry_run_body_mode` cases above 5 s, including `rejected_standalone_task_group_dry_does_not_register` at 6.476 s and `selection_data_in_child_prompt_overrides_is_accepted` at 5.114 s, against 3.543 s and 4.053 s alone. Under the loaded-host rule those need the exact-test isolated runs, and the native-only final timing that the plan schedules for Phase 3's ledger.

### Slow tests

- Linux: none at or above 5.0 s in either area's full run.
- macOS: none in the three changed packages.
- Windows and WSL2: package-run lists inflated by the overlapped legs (above). Every changed case sampled alone on Windows was under 5 s, slowest 4.315 s.
- Attempts this phase:
    - DMLS bundle staging: one repair, the shared prepared bundle. The general DMLS session-startup cause is closed at two attempts.
    - The two named `dry_run_body_mode` cases: one repair, the split.
    - `compose_after_initialize` and `supplied_section_recovery`: second and last attempt.
    - `initialize_state_matrix`: no change; the dependency's two attempts are spent.
- Before/after process counts are in the Wave 1 notes.
- No third attempt was made on anything, and no `slow_` prefix, timeout override, or dropped case was used.

### Requirement-to-test map

| Requirement (Phase 1) | Test(s) |
| --- | --- |
| Shared, complete, per-format, read-only bundle staging with private copies | `darkmatter-lsp::l1 claudine_schema_discovery::a_prepared_bundle_is_complete_shared_and_copied_privately`, plus the cold-cache rerun of the 58-test discovery + key-parity slice for the publication race |
| Real discovery from a fresh install; dependency paths under the private bundle | `claudine_schema_discovery::a_misspelled_long_form_key_is_reported_under_start_without_a_schema_pointer`, `claudine_schema_discovery::the_effective_schema_in_the_repository_is_the_registered_bundle` (both on `Fixture::install_fresh`) |
| Format 4 descriptor still loaded and observed through the shared copy | `claudine_schema_discovery::markdown_states_*` (the tests on `Fixture::with_sequence_states`) |
| Shared-fixture users keep their assertions | every test that calls `Fixture::new`, in the full darkmatter-lsp run (2,481 passed) |
| Live refusal and dry non-registration of a rejected standalone task group, split | `claudine-cli::l1 dry_run_body_mode::rejected_standalone_task_group_live_refuses`, `…_dry_does_not_register` |
| Container selection warning and its corrected input, split, one spawn each | `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`, `dry_run_body_mode::selection_data_in_child_prompt_overrides_is_accepted` |
| Registration admission rows keep the shared dry assertions | the `registration_admission_cases!` tests in `dry_run_body_mode` (through `assert_admission_report`) |
| Darkmatter construct × mutation × file state, both allowances | `darkmatter-cli::l1 compose_after_initialize::<construct>::<mutation>_{old,new}_present` (48), guard `every_mutation_has_a_generated_test_for_every_construct` |
| Supplied-section recovery rows, empty-set control, denial by stop cause | `supplied_section_recovery::{ordinary,lifecycle}_supplied_section_recovery_is_one_row::*` (12), `supplied_section_recovery::{ordinary,lifecycle}_denial_keeps_one_supplied_section_row::*` (16), guard `every_key_and_flag_has_a_generated_test` |
| Component index wording and links | rendered check above (documentation; no test) |

No test failed at any point in this phase, and no failure was pre-existing.

## Phase 2

Started from commit `f72d1d8a6` (Phase 1 committed). Every edit in this phase is test code; no production code changed, because every section 4 contract already held on the finished event-templates tree. Each new assertion was checked to bite: the one that did not match the first time (the recovered link's text) was corrected to the real output after reading it, and the retired-selector assertion was tightened after reading the real stderr.

### Section 4 command-to-test map

| Section 4 check | Executing test(s) |
| --- | --- |
| Default warning | `darkmatter-cli::l1 user_event_occurrences::an_undefined_variable_is_one_json_warning` (new): exit 0, empty stderr, one row with code, `warn`, `type`, `subtype`, array `trail`/`related`, document `Hello` |
| Deny all | `user_event_occurrences::deny_all_preserves_the_undefined_variable_json_warning` (new): exit 1, empty stderr, `document: null`, same row shape |
| Lifecycle identity | `user_event_occurrences::a_policy_stop_retains_the_json_envelope_and_warning_grade` (extended): adds `document: null`, the shared shape, exactly one failed-stage `event:failed` and `clock=` entry, and `clock=` code/at equal to the diagnostic's `code`/`at` from that invocation; `handler_record` exact comparison kept. `a_warning_allows_composed_but_a_policy_stop_runs_failed_and_finalize_once` (extended): a JSON warning-only run of the same handler document has `composed` and no `failed` stage |
| Deny one code | `user_event_occurrences::exact_interpolation_selector_keeps_warning_grade` (new): exit 1, empty stderr, null document, row still `warn`; condition-site control `exact_site_selector_preserves_the_other_undefined_site` kept |
| Retired selector (kept contract) | `user_event_occurrences::retired_interpolation_selector_is_refused` (new): exit 2, stderr contains ``unknown identifier `dm.expression.undeclared_property` ``, empty stdout |
| Unknown inclusion option | existing `ordinary_warning_events::unknown_file_option_keeps_its_included_text` and `ordinary_warning_events::exact_deny_reaches_the_same_classified_warning_and_handler` (unchanged) |
| Ping without a grant | `ordinary_warning_events::unapproved_ping_keeps_its_null_result_and_remedy` (extended: `10.99.1.5`, `detail.reason == "icmp_not_granted"`); `darkmatter markdown::compose::tests::icmp::an_empty_grant_sends_no_ping` (new: empty grant, scripted probe log empty, `Before[]After`, one warning); positive control `a_granted_ping_resolves_through_the_pipeline`; CIDR control `compose_icmp::an_ungranted_target_is_denied_with_one_warning` kept |
| Missing hyperlink | `compose_missing_target_recovery::an_absent_link_target_recovers_under_its_allowance` (extended): `[x](./gone.md)`; no-allow JSON run exits 1 with only `link/missing-file` and a null document; allowed runs (direct and lifecycle) exit 0 and keep `[x](gone.md)` |
| Conflicting model inputs | `claudine-cli::l1 restored_events::selection_conflict_uses_the_active_entry` (extended, all 12 cases): `compose --model one model=two`; prompt's agent is Goose; live rows assert empty stdout and exactly one `■` header besides the existing exit 2, title/code, absent marker; the live `compose --model` case adds a positive control (same prompt and flag without the setter: exit 0, one marker line) |
| Human timestamp | `user_event_timestamps::timestamp_opt_in_changes_only_human_entries` (strengthened): exactly one `■ Warning:` header ending in `HH:MM:SS ±HH:MM` with the local offset, no time without the flag; `timestamps_leave_a_parsed_data_failure_on_stdout_only` unchanged; the deny-all human route in `a_warning_allows_composed_…` now passes `--output markdown` explicitly and keeps `assert_header_time` |
| Schema result (kept contract) | `schema_validate::schema_validate_json_type_problem_keeps_per_file_fields` (new): exit 1, empty stderr, one problem `kind: type`, `path: /count`, `line: 2`, `column: 8`, nonempty message; compose side `compose_data_output::schema_and_parse_failures_are_located_in_the_frontmatter` (unchanged) |
| Migration table use | audit below |

### Migration lookup audit (tree `f72d1d8a6` + Phase 2 working changes)

Searched all tracked and untracked `*.rs` for `CROSSWALK`, `user_events::migration`, `migration::`, `replacement(`, `use … migration`, glob imports of `user_events::*`, and `pub use`/`pub mod migration`.

- `CROSSWALK` (`darkmatter/lib/src/user_events/migration.rs:16`) is read in production only by `replacement` (same file, line 273). Its other readers are tests: `darkmatter/lib/tests/l1/user_event_migration.rs` and `darkmatter/dmls/tests/common/mod.rs`.
- `user_events/mod.rs` declares `pub mod migration` and re-exports nothing from it; no alias or glob import of the module exists.
- Production consumers of `replacement`: `darkmatter/cli/src/args/policy.rs` in `PolicyCommand::deny_codes` (line 69), `ResolvedPolicy::resolve` (573), `ResolvedPolicy::recovers` (587); `darkmatter/lib/src/markdown/compose/policy.rs` in `BlockingPolicy::blocks` (204). These are exactly the four planned sites.
- Filtered out: test-only callers in `claudine/cli/tests/l1/{dry_run_check,error_renderer_corpus}.rs`, `claudine/lib/src/composition/error/user_events/tests.rs`, `claudine/lib/tests/l1/user_event_migration.rs`, `darkmatter/dmls/tests/…`, `darkmatter/lib/tests/l1/…`; the unrelated `claudine::composition::sequence::removed::replacement` (removed-key advice); the configuration `config::migration`/`migration_receipt` modules in both crates; `ComposeReport`'s "replacement(s)" summary text.
- Classification sources: `UndefinedValue::occurrence` picks its code from the typed `ValueSite`; `document_reference::attach` takes the occurrence or pending facts on the issue, else `document_reference::classification`, a typed match on `ReferenceIssueCode`/`ReferenceKind`; `RestoredDiagnostic::new` builds the occurrence from the snapshot's own code (`user_events::from_snapshot` → `snapshot_occurrence`) and `from_captured_snapshot` keeps the captured occurrence; `document_entries_text_with_timestamps` renders `record.event.occurrence()` or the record itself. None consults the migration table. No regression found; nothing rerouted.

### Focused contract runs (Linux)

Run with `just test-slice` (slices combined several of the named modules; total coverage is the same):

- `package(darkmatter-cli) & (test(/^user_event_occurrences::/) | test(/^user_event_timestamps::/) | test(/^compose_missing_target_recovery::/))`: first run failed `an_absent_link_target_recovers_under_its_allowance` (composed text is `[x](gone.md)`, see decisions); after the correction 62/62 passed.
- `package(darkmatter-cli) & (test(/^schema_validate::schema_validate_json/) | test(/^compose_data_output::/) | test(=user_event_occurrences::retired_interpolation_selector_is_refused))`: 25/25.
- `(package(darkmatter-cli) & (test(/^ordinary_warning_events::/) | test(/^compose_icmp::/))) | (package(darkmatter) & test(/markdown::compose::tests::icmp::/))`: 30/30; `an_empty_grant_sends_no_ping` confirmed run by exact name.
- `package(claudine-cli) & test(/^restored_events::/)`: 13/13.

All new or changed tests ran well under 1 s.

### Test scope brackets

- **Bracket 1 (changed symbols).** Only test functions changed, so the bracket is the edited tests and their modules: the four focused slices above, all green. `hug blast-radius` was not needed: no non-test declaration changed.
- **Bracket 2 (changed packages in full).** `darkmatter/`: `just test --no-fail-fast`: 20,258 passed, 10 skipped, 0 failed, none at or above 5 s (darkmatter 14,383; darkmatter-cli 3,367; darkmatter-lsp 2,481; zed-dmls-cli 27), 2 min 18 s. `claudine/`: `just test --no-fail-fast`: 17,837 passed, 16 skipped, 0 failed, none at or above 5 s, 11 min 29 s. A first Claudine attempt was stopped by my own 10-minute command timeout at 14,098/17,837 with no failures, and was rerun in full. Host load during the Claudine run was about 20 on 16 cores. `just lint` passed in both areas.
- **Bracket 3 (dependents).** Skipped. No exported signature, type, diagnostic, serialized shape, or CLI output changed: the phase edits only test code, and no existing test of a public surface needed a new expected value. The one changed expectation (`[x](gone.md)`) records output that the composer already produced.
- **Gate scope command.** `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` → `packages: [claudine-cli, darkmatter, darkmatter-cli, test-toolkit]`, `change_class: package`. Gates were required and ran.

### Cross-OS

No `#[cfg]` code, path handling, file-system access, or process spawning changed in production code, so this phase needs no package-level cross-OS check; that is left to Phase 3. The plan's contract checkpoint asks for focused native Windows slices, and they ran one after another on build-win (tested tree `2a403e4582b95f5bdc0a51bd19268c36da57fdcd`, the working tree with these edits; the runner published no observation because it is not the head's tree):

| Package | Tests run | Result |
| --- | --- | --- |
| darkmatter-cli | `user_event_occurrences::a_policy_stop_retains_the_json_envelope_and_warning_grade` (1.152 s), `user_event_timestamps::timestamp_opt_in_changes_only_human_entries` (1.228 s) | 2 passed |
| darkmatter | `markdown::compose::tests::icmp::ac6_an_ungranted_ping_warns_once_and_sends_nothing` (0.197 s), `…::an_empty_grant_sends_no_ping` (0.209 s) | 2 passed |
| claudine-cli | `restored_events::selection_conflict_uses_the_active_entry::case_{1..6}::dry_run_{1_false,2_true}` (0.138–2.559 s; slowest `case_1::dry_run_1_false`, the one with the positive launch control) | 12 passed |

No test failed or was slow on Windows. WSL2 and macOS were not run in this phase.

### Slow tests

None. Both full Linux runs recorded no test at or above 5 s.

### Requirement → test summary

All section 4 rows have named L1 coverage (table above). No regression test needed to fail first: no reported defect was being fixed, and every pinned contract already held. Nothing was skipped and no pre-existing failure was seen.

## Phase 3

- Started 2026-12-10 on `feat/fix-sequence` at `f72d1d8a6`, with the Phase 2 edits still uncommitted in the working tree (they are part of the source under verification). Host: Linux, 16 cores, load average 2.5 at start.

### Tested source tree

Every final correctness run used the same source: `f72d1d8a6` plus the uncommitted Phase 2 edits plus the opening line of this section. `cross-check` committed that working tree as tested tree `9e5d27fe17682b326332391c74303a148a60d93e` for all five Windows legs and all four macOS legs (the banners print it as `cross-check-tree`). The Linux runs ran on the same working tree. The isolated Windows timing runs came later, on trees `9edf4b31f…` and `959c9623f…`. Those differ from `9e5d27fe1` only in `plan.md` checkboxes, so their source is identical. No runner published an observation, because the tested tree is not a pushed head's tree (`publishing no windows-latest observation - the remote tested tree 9e5d27fe1 is not this head's tree 5211f2ec6`). That is expected for a working-tree run.

### Wave 4: Linux final gates

Each area ran once, one after the other, while the Windows and macOS legs ran on their own rigs.

| Area | Command | Result | Duration | Host load (16 cores) |
| --- | --- | --- | --- | --- |
| `darkmatter/` | `just test --no-fail-fast` | 20,258 passed, 10 skipped, 0 failed; `L1 run recorded: 20258 test(s), none at or above 5.0s`; slowest 4.166 s | 149.9 s | load average 2.2 at start, 24.5 at end |
| `claudine/` | `just test --no-fail-fast` | 17,837 passed, 16 skipped, 0 failed; none at or above 5.0 s; slowest 4.399 s | 764.6 s | 22.9 at start, 27.5 at end |
| `darkmatter/` | `just lint` | passed | | |
| `claudine/` | `just lint` | passed | | |

`just check-tier-coverage darkmatter` and `just check-tier-coverage claudine` both report `Stranded (0)`.

These two full runs are the Linux in-package timing evidence. Linux timings for the named cases:
- `dry_run_body_mode::rejected_standalone_task_group_live_refuses` 2.670 s, `…_dry_does_not_register` 1.675 s, `selection_data_on_containers_points_to_the_child_prompt` 2.063 s, `selection_data_in_child_prompt_overrides_is_accepted` 2.661 s
- `launch_refusal_blocks::sequence_tasks::a_provider_tail_mismatch_decided_at_launch_names_the_task` 1.694 s
- `claudine_schema_bundle::depth_four_sequence_controls_and_defects_are_located` 0.915 s, `…depth_four_group…` 0.840 s
- `finding_identity_matrix::recoveries_before_a_childs_own_policy_stop::human_reports` 1.543 s, `lifecycle_reports` 1.714 s

### Wave 4: native Windows suites (`build-win`, tree `9e5d27fe1`)

Command: `just cross-check <package> --os windows`, unfiltered, archive mode, from the root. The five legs ran one after another, with no WSL leg running on the rig. Every leg printed `cross-check-manifest-exit: 0`, so its expected-test listing matched the reports.

| Package | Result | Duration | Tests ≥ 5 s in the package run |
| --- | --- | --- | --- |
| darkmatter | 14,316 passed, 66 skipped, 0 failed | 301.6 s | 3 (max 6.207 s) |
| darkmatter-cli | 3,350 passed, 86 skipped, 0 failed | 161.5 s | 0 |
| darkmatter-lsp | 2,477 passed, 9 skipped, 0 failed | 175.6 s | 50 (max 7.142 s) |
| claudine | 8,122 passed, 6 skipped, 0 failed | 553.3 s | 0 |
| claudine-cli | 7,893 passed, 13 skipped, 0 failed | 1,145.2 s | 17 (max 6.209 s) |

**Native Windows evidence: passing for all five packages.** There are no failures, so `os-failing` is not set on this spec.

Explicit Windows passes (PASS lines from the package runs above):

| Case | Windows |
| --- | --- |
| `darkmatter::l1 declined_path_transclusion::fail_fast_surfaces_the_declined_child_link_as_an_error` | PASS 0.132 s |
| `darkmatter::l1 findings::reported_codes::pending_section_target` | PASS 0.195 s |
| `darkmatter::l1 findings::reported_codes::remote_needs_approval` | PASS 0.230 s |
| `darkmatter::l1 findings::reported_codes::transclusion_failure` | PASS 0.222 s |
| `darkmatter::l1 findings_portable_paths::windows::a_drive_letter_absolute_reference_is_slash_data_and_relative_for_a_person` | PASS 0.090 s |
| `darkmatter-cli::l1 compose_combined_report::notes_md_json_carries_both_findings_in_one_envelope` | PASS 0.291 s |
| `darkmatter-cli::l1 schema_validate_baseline_selection::a_broken_baseline_is_one_coded_entry_on_stderr` | PASS 0.254 s |
| `darkmatter-lsp::l1 claudine_editor_parity::the_cli_accepted_depth3_raises_no_schema_diagnostic` | PASS 4.516 s |
| `darkmatter-lsp::l1 recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics` | PASS 2.662 s |
| `claudine-cli::l1 launch_refusal_blocks::sequence_tasks::a_provider_tail_mismatch_decided_at_launch_names_the_task` (the original 7.200 s timing case) | PASS 2.397 s |
| `darkmatter-cli::l1 claudine_schema_bundle::depth_four_sequence_controls_and_defects_are_located` | PASS 3.596 s |
| `darkmatter-cli::l1 claudine_schema_bundle::depth_four_group_controls_and_defects_are_located` | PASS 3.646 s |
| `darkmatter-cli::l1 finding_identity_matrix::recoveries_before_a_childs_own_policy_stop::human_reports` | PASS 3.931 s |
| `darkmatter-cli::l1 finding_identity_matrix::recoveries_before_a_childs_own_policy_stop::lifecycle_reports` | PASS 4.227 s |

The eight line-wrap cases in `dry_run_body_mode` (`ordered_collisions!` entries) all passed: `competing_groups_without_registration` 4.028 s, `competing_groups_with_chained_registration` 4.286 s, `same_group_keeps_deferred_and_immediate_targets` 4.255 s, `same_group_keeps_two_immediate_targets` 4.121 s, `same_group_keeps_two_deferred_targets` 4.348 s, `registration_between_competing_groups` 4.416 s, `referenced_group_conflict_precedes_competing_group` 4.682 s, and `referenced_sequence_preserves_conflict_order` 4.326 s.

Rig load: the rig has 12 logical processors. I sampled `Win32_Processor.LoadPercentage` every 30 s over SSH. The sampler failed during the darkmatter and darkmatter-lsp legs: one reading of 6 % at 09:30, during the claudine compile. From the claudine test phase on it worked: 27–68 % through the claudine leg, and 93–99 % for most of the claudine-cli leg (40 samples, 27 of them at 93 % or higher). A full nextest package run keeps all 12 processors busy, so I treated every package-run figure from 5 s up to 10 s as a loaded-host result and timed each one alone (below).

### Wave 4: macOS focused evidence (`bolt`, tree `9e5d27fe1`)

There was no earlier macOS evidence for this tree (Phase 1's full-package macOS runs were on `819b237b6`, before the Phase 2 edits). So I ran `just cross-check <package> --os macos <module filters>` with the Phase 1 and Phase 2 module selections. The `just: command not found` failure did not recur.

| Package | Filters | Result | Slowest |
| --- | --- | --- | --- |
| darkmatter-lsp | `claudine_schema_discovery::` `claudine_schema_key_parity::` | 58 passed | 2.587 s |
| darkmatter-cli | `compose_after_initialize::` `supplied_section_recovery::` `user_event_occurrences::` `user_event_timestamps::` `compose_missing_target_recovery::` `schema_validate::` `ordinary_warning_events::` | 264 passed | 2.523 s |
| darkmatter | `markdown::compose::tests::icmp::` | 10 passed | 0.043 s for the new case |
| claudine-cli | `dry_run_body_mode::` `restored_events::` | 144 passed | 3.730 s |

I checked by name that the new or extended tests ran, for example `a_prepared_bundle_is_complete_shared_and_copied_privately`, `an_empty_grant_sends_no_ping`, `schema_validate_json_type_problem_keeps_per_file_fields`, `retired_interpolation_selector_is_refused`, `an_absent_link_target_recovers_under_its_allowance`, and the four split `dry_run_body_mode` cases. This is filtered, targeted evidence. It does not establish a macOS package pass. No test failed, and none took 5 s or more.

WSL2 was not run in this phase. It keeps its normal evidence path (the nightly schedule). Phase 1's WSL2 package runs passed on `819b237b6`.

### Closing checkpoint: timing evidence ledger

**Linux.** Neither full run had a case at or above 5 s, so the Linux ledger is empty.

**Native Windows.** 70 package-run cases took 5.0–7.2 s. None reached 10 s. Under the loaded-host rule, each needed a run alone. I ran each package's list once, serially, with `just cross-check <package> --os windows --test-threads 1 <names…>` (see `decisions-for-review`). Each run executed exactly the named tests: 3, 50, and 17. **Every case ran under 5 s alone**, so none is slow, and no repair attempt was needed or made.

| Package | Test | Package run (loaded) | Alone |
| --- | --- | --- | --- |
| darkmatter | `schema_enhancements_matrix::raw_schema::raw_json_schema_keyword_matrix` | 5.592 s | 2.194 s |
| darkmatter | `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | 5.240 s | 1.854 s |
| darkmatter | `user_event_catalog::every_template_refuses_an_unread_detail_declaration` | 6.207 s | 2.628 s |
| darkmatter-lsp | `claudine_editor_parity::depth4_start_else_branch_hovers_generated_verbs_and_parameters` | 5.247 s | 2.830 s |
| darkmatter-lsp | `claudine_editor_parity::depth4_start_then_branch_completes_generated_verbs_and_parameters` | 5.110 s | 2.959 s |
| darkmatter-lsp | `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters` | 5.412 s | 2.898 s |
| darkmatter-lsp | `claudine_editor_parity::the_registered_loop_hovers_inline_and_completes_its_keys` | 5.163 s | 2.688 s |
| darkmatter-lsp | `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations` | 5.684 s | 2.968 s |
| darkmatter-lsp | `claudine_schema_discovery::a_scalar_inline_prompt_is_reported_at_prompt` | 5.200 s | 2.778 s |
| darkmatter-lsp | `claudine_schema_discovery::md_and_claudine_type_their_own_event_names` | 5.033 s | 2.884 s |
| darkmatter-lsp | `claudine_schema_discovery::removed_sequence_keys_are_reported_at_their_paths` | 5.105 s | 2.809 s |
| darkmatter-lsp | `claudine_schema_discovery::renamed_events_hover_with_the_claudine_name` | 5.021 s | 2.757 s |
| darkmatter-lsp | `claudine_schema_discovery::sequence_documents_use_the_state_trigger_or_the_yaml_kind` | 5.022 s | 2.872 s |
| darkmatter-lsp | `claudine_schema_discovery::trigger_payload_items_and_values_complete_without_a_schema` | 5.305 s | 2.757 s |
| darkmatter-lsp | `claudine_schema_discovery::trigger_payload_keys_complete_without_a_schema` | 5.522 s | 2.877 s |
| darkmatter-lsp | `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema` | 5.079 s | 2.784 s |
| darkmatter-lsp | `claudine_schema_key_parity::a_group_schema_cannot_declare_closed_group_keys` | 5.245 s | 2.671 s |
| darkmatter-lsp | `claudine_schema_key_parity::a_task_containers_schema_does_not_declare_task_file_keys` | 5.183 s | 2.799 s |
| darkmatter-lsp | `claudine_schema_key_parity::referenced_markdown_catalog_and_yaml_publish_keys_from_each_entry` | 5.247 s | 2.637 s |
| darkmatter-lsp | `claudine_schema_key_parity::referenced_markdown_group_and_yaml_publish_group_and_leg_keys` | 5.030 s | 2.679 s |
| darkmatter-lsp | `claudine_schema_key_parity::referenced_markdown_task_and_yaml_use_the_same_closed_role` | 5.028 s | 2.919 s |
| darkmatter-lsp | `claudine_schema_key_parity::utf16_crlf_publishes_the_runtime_findings` | 5.256 s | 2.641 s |
| darkmatter-lsp | `claudine_schema_key_parity::utf16_lf_publishes_the_runtime_findings` | 5.016 s | 2.682 s |
| darkmatter-lsp | `claudine_schema_key_parity::utf8_crlf_publishes_the_runtime_findings` | 5.248 s | 2.726 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` | 6.074 s | 3.096 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_inline_sequence` | 5.079 s | 2.712 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_leave_data_when_untyped` | 5.147 s | 2.651 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_markdown_root_lifecycle` | 5.436 s | 2.754 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_nested_lifecycle` | 5.300 s | 2.626 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_root_folded` | 5.067 s | 2.536 s |
| darkmatter-lsp | `claudine_task_guards::task_guards_root_literal` | 5.256 s | 2.501 s |
| darkmatter-lsp | `current_member_diagnostics::default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` | 7.132 s | 3.494 s |
| darkmatter-lsp | `current_member_diagnostics::filter_callback` | 5.028 s | 2.719 s |
| darkmatter-lsp | `current_member_diagnostics::sequence_task_guard_known` | 5.168 s | 2.804 s |
| darkmatter-lsp | `current_member_sites::every_frontmatter_expression_site_answers_for_the_member_under_the_cursor` | 5.658 s | 1.934 s |
| darkmatter-lsp | `current_member_sites::unidentified_documents_and_unmarked_text_get_no_pid_answer` | 5.502 s | 1.857 s |
| darkmatter-lsp | `edit_action_editor::claudine_completion_offers_edit_in_initialize_and_start_and_hover_describes_it` | 6.085 s | 2.487 s |
| darkmatter-lsp | `edit_action_editor::claudine_malformed_operands_are_diagnosed_where_written_in_both_branches` | 5.840 s | 2.418 s |
| darkmatter-lsp | `edit_action_editor::claudine_motivating_workflow_raises_no_schema_diagnostic` | 5.862 s | 2.316 s |
| darkmatter-lsp | `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_00` | 5.919 s | 2.522 s |
| darkmatter-lsp | `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_01` | 5.854 s | 2.410 s |
| darkmatter-lsp | `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_02` | 5.703 s | 2.300 s |
| darkmatter-lsp | `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_03` | 5.508 s | 2.319 s |
| darkmatter-lsp | `entry_point_parity::dmls_entry_points_agree_on_every_reference_part_04` | 5.566 s | 2.269 s |
| darkmatter-lsp | `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | 5.618 s | 2.805 s |
| darkmatter-lsp | `lifecycle_host_profile::resume_pacing::resume_completes_delay_backoff_and_backoff_values` | 5.567 s | 2.864 s |
| darkmatter-lsp | `registered_error_codes::nested_event_fields::shared_lists_keep_their_item_fields_and_cause_stops_after_one_level` | 5.305 s | 2.752 s |
| darkmatter-lsp | `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` | 7.142 s | 3.784 s |
| darkmatter-lsp | `registered_error_codes::recovery_codes::both_codes_complete_wherever_codes_are_completed` | 5.558 s | 2.874 s |
| darkmatter-lsp | `registered_error_codes::recovery_codes::the_outer_detail_and_the_cause_detail_narrow_independently` | 5.851 s | 3.333 s |
| darkmatter-lsp | `registered_error_codes::the_cause_code_and_detail_complete` | 5.022 s | 2.312 s |
| darkmatter-lsp | `registered_error_codes::the_shared_list_codes_are_known_beside_the_hosts_own` | 5.126 s | 2.388 s |
| darkmatter-lsp | `registered_error_codes::valid_handlers_are_clean` | 5.132 s | 2.409 s |
| claudine-cli | `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` | 5.478 s | 4.669 s |
| claudine-cli | `doctor::a_repaired_home_exits_zero_and_a_second_run_changes_nothing` | 5.002 s | 3.494 s |
| claudine-cli | `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | 6.209 s | 4.209 s |
| claudine-cli | `dry_run_body_mode::admitted_standalone_task_group_registers` | 5.183 s | 4.024 s |
| claudine-cli | `dry_run_body_mode::rejected_selected_catalog_group_does_not_register` | 5.208 s | 3.744 s |
| claudine-cli | `dry_run_body_mode::removed_external_group_grammar_does_not_register` | 5.166 s | 3.876 s |
| claudine-cli | `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | 5.305 s | 3.907 s |
| claudine-cli | `dry_run_body_sections::prompt_success_adds_section` | 5.200 s | 3.679 s |
| claudine-cli | `dry_run_body_sections::task_file_references_rewritten_sequence` | 5.460 s | 4.119 s |
| claudine-cli | `dry_run_root_probe::kind_task_file::nonzero_completes` | 5.489 s | 3.713 s |
| claudine-cli | `dry_run_root_probe::kind_task_file::refused_at_its_position` | 5.178 s | 3.503 s |
| claudine-cli | `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::finalize` | 5.110 s | 3.408 s |
| claudine-cli | `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::initialize::matching` | 5.002 s | 3.604 s |
| claudine-cli | `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching` | 5.214 s | 3.490 s |
| claudine-cli | `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::unrelated` | 5.004 s | 3.287 s |
| claudine-cli | `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::finalize::matching` | 5.046 s | 3.582 s |
| claudine-cli | `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | 5.617 s | 3.306 s |

Before and after, by group (earlier figures are from the records named in the spec and in Phase 1; split cases are noncomparable with the aggregate tests they replaced):

- **darkmatter-lsp.** Before: 59 tests at 5 s or more in the event-templates Phase 4 Windows run, up to 8.49 s; 152 in the log-entries baseline, up to 7.774 s. Now: 50 in the package run, up to 7.142 s, and 1.857–3.784 s alone.
    - **Fixture assembly versus the rest of startup.** Fixture assembly is the part Phase 1 shared. Each test used to write and hash the 24-file bundle. Now it copies a prepared, read-only directory, and the new regression case that exercises that path takes 0.02 s on Linux and 0.070 s on macOS. The remaining per-test cost is the server's own work: session start, `HostPreparation::run`, and the per-session registration load of the private copy. This phase did not change it, because the earlier work spent its two attempts on general DMLS session startup. That remainder is what the 1.9–3.8 s Windows alone-times measure.
    - The fresh-install controls (`a_misspelled_long_form_key_…` and `the_effective_schema_in_the_repository_is_the_registered_bundle`) are not in the 5 s list.
- **darkmatter-cli.** Before: four slow tests in `compose_after_initialize` and `supplied_section_recovery`, up to 5.48 s. Now: no test at 5 s or more in the Windows package run.
    - Subprocess counts were unchanged in total, but spread over more tests: `compose_after_initialize` went from 24 tests × 4 launches to 48 × 2 (96 either way). `supplied_section_recovery` recovery rows went from 28 launches to 24, and its denial rows from 8 tests × 6 launches to 16 × 3 (48 either way).
    - The depth-four schema cases (previously 5.03 s at four workers, 4.40 s alone) now take 3.596 s and 3.646 s in the Windows package run. The child policy-stop cases (previously 5.07 s and 4.58 s) take 3.931 s and 4.227 s.
- **claudine-cli.** Before: 76 tests at 5.0–6.48 s in the event-templates Phase 4 Windows run, including 20 in `initialize_state_matrix` and four in `dry_run_body_mode`. Now: 17 in the package run, at 5.0–6.2 s, all under 5 s alone.
    - No `initialize_state_matrix` test reached 5 s.
    - The four split `dry_run_body_mode` cases (2 launches each before, 1 each after) are not in the list. Only other cases in that module appear, all under 5 s alone.
    - The prior launch-refusal timing (7.200 s, the case behind the log-entries `os-failing: windows`) is now 2.397 s in the package run.
- **darkmatter.** Three cases in untouched modules, at 5.2–6.2 s in the package run and 1.9–2.6 s alone.

No assertion failure, timeout, or missing required run remains.

### Closing checkpoint: follow-up closure

**Outcome by spec section**

1. **Slow L1 tests on native Windows.** Resolved. DMLS shares immutable bundle preparation across processes while each test keeps a private copy, workspace, and session (Phase 1). The named Darkmatter CLI and Claudine CLI cases were split or bounded (Phase 1). In the final native Windows suites, every case at 5 s or more in a package run measured under 5 s alone (ledger above).
2. **Complete native Windows results.** Passing. All five packages passed in full on tree `9e5d27fe1`, with explicit passes for all nine historical failures, the original timing case, the eight line-wrap cases, the two depth-four cases, and the two policy-stop cases. macOS: focused evidence passed (table above).
3. **Component layout and style contract.** Done in Phase 1. I rechecked it on this tree from the repository root: `md compose biscuit-terminal/docs/components/index.md --output markdown | md render - --output html` exited 0. The output has `<a href="biscuit-terminal/lib/src/components/renderable.rs"><code>TerminalRenderable</code></a>` and `<a href="renderable/docs/layout-and-style.md">Renderable layout and style guide</a>`, both targets exist, and the introduction has no feature link and no `../` climb.
4. **Public behavior after the event-templates fix.** Holds. The command-to-test map is in `## Phase 2` ("Section 4 command-to-test map"). All of those tests passed in this phase's full Linux runs, on Windows (full packages), and on macOS (focused modules).

**Migration audit, rechecked on tree `9e5d27fe1`.** I repeated the Phase 2 search over tracked `*.rs` files: `CROSSWALK`, `user_events::migration`, `migration::replacement`, `use … migration` imports, glob imports of `user_events::*`, `pub use`/`pub mod migration`, and `replacement(` outside tests. The result is unchanged:
- `CROSSWALK` is read in production only by `replacement` (`darkmatter/lib/src/user_events/migration.rs:273–274`).
- The only production callers of `replacement` are `darkmatter/cli/src/args/policy.rs:69`, `:573`, and `:587`, and `darkmatter/lib/src/markdown/compose/policy.rs:204`.
- No re-export, alias, or glob import exists.
- The other `migration` imports are the unrelated configuration modules (`config::migration`, `migration_receipt`).

**Evidence mapped to the earlier review's rows.** The earlier feature's `review-1.md` is left as the historical record; nothing in it was edited.

| Row | Subject | Evidence | Status |
| --- | --- | --- | --- |
| `R1-F10` | Windows timing finding (the 7.200 s launch-refusal case) | Five complete Windows L1 passes on `9e5d27fe1`. The case passed at 2.397 s. All 70 cases at 5–10 s in a loaded package run were under 5 s alone. | resolved |
| `R1-F10.44` | Darkmatter CLI | 3,350 passed, none at 5 s or more; `compose_after_initialize` and `supplied_section_recovery` split (Phase 1) | resolved |
| `R1-F10.45` | DMLS | 2,477 passed; shared bundle preparation (Phase 1); 50 package-run cases at 5.0–7.1 s were 1.9–3.8 s alone; remaining cost is session startup, whose two attempts are spent | resolved; startup cost documented |
| `R1-F10.46` | Claudine CLI | 7,893 passed; 17 package-run cases at 5.0–6.2 s were 3.3–4.7 s alone; `dry_run_body_mode` split (Phase 1) | resolved |
| `R1-F10.47` | Depth-four schema cases | sequence 3.596 s and group 3.646 s on Windows (0.915 s and 0.840 s on Linux) | resolved |
| `R1-F10.48` | Child policy-stop cases | `human_reports` 3.931 s and `lifecycle_reports` 4.227 s on Windows (1.543 s and 1.714 s on Linux) | resolved |

**Acceptance criteria, checked against the final tree**

1. Linux `just test` passes in both areas; no timing finding. Met.
2. All five native Windows L1 suites pass on one tree; the named cases have explicit passes; the timing record accounts for the split and slow cases; macOS evidence is recorded. Met.
3. The DMLS fixture shares preparation, with private sessions and every assertion kept; the remaining setup cost and the attempts are recorded. Met.
4. The component index explains the contract and links the terminal trait source with a repository-root path. Met.
5. Section 4 has named L1 coverage and a recorded migration audit. Met.
6. `just lint` passes in both areas, and the rendered documentation check passed. Met.

**Outstanding:** none. The follow-up stays in the active `fixes/` directory for review.

### Test scope brackets

- **Bracket 1 and Bracket 3.** This phase changed no source, only the plan and this log, so neither bracket applies.
- **Bracket 2.** The final gates above: full `just test --no-fail-fast` and `just lint` in both areas, on the final source.
- **Cross-OS.** Applied to the whole plan, the cross-OS check was needed: Phase 1's DMLS fixture does cross-process file locking, a directory rename, and copies. Every package the plan changed was tested at package level on native Windows: `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, and `claudine-cli`, plus `claudine`, which the plan requires. macOS ran the focused modules the plan asks for. Phase 1 also has full macOS and WSL2 package runs of the three packages it changed. `biscuit-terminal` changed only a doc.
- **Gate scope command** (run after the final edits): see the last line of this section.
- `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` → `packages: [claudine-cli, darkmatter, darkmatter-cli, test-toolkit]`, `change_class: package`. These packages come from the still-uncommitted Phase 2 test edits, not from this phase. The gates were required and ran (above).
