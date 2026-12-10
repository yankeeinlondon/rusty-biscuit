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
message-to-agent: |-
    Phase 1 is complete and green on Linux (both areas' full `just test` and `just lint`) and in package-level cross-checks of darkmatter-lsp, darkmatter-cli, and claudine-cli on Windows, WSL2, and macOS (tree 819b237b6).
    Three things to know:
    1. Never run a `--os windows` leg and a `--os wsl` leg at the same time. The Phase 1 prompt said to run the OSes concurrently, and I did; the OS skill (`.claude/skills/os/build-hosts.md`) records that those two legs slow each other severalfold. That run's Windows and WSL2 slow-test lists (Windows claudine-cli 639, WSL2 705) are noncomparable and must not feed Phase 3's timing ledger. Run Windows to completion first, then WSL, and macOS alongside either.
    2. `initialize_state_matrix.rs` was left with its existing names (`with_the_old_file` / `with_the_new_file`, `an_assigned_value_is_judged_at_launch::*`, `a_real_preflight_report_judges_the_inputs_initialize_left`, `a_real_sequence_launches_when_initialize_assigns_the_required_input`), not the plan's `old_present` / `assigned_at_launch` / `skipped_branch_refuses` names. It is recorded in `decisions-for-review`; use the existing names in Phase 3 selections.
    3. The DMLS fixture now publishes shared bundles under `<test exe dir>/dmls-claudine-bundle-fixtures/<key>`. A changed `BUNDLE` member or descriptor selects a new key automatically; bump `STAGING_LAYOUT_VERSION` only if `write_bundle` changes its layout without changing an input.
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
