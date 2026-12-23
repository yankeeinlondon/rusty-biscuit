---
kind: plan
total-phases: 3
created: 2026-12-06
status: planned
phase: 4
agent: codex/gpt-6.2-sol
yolo: 'true'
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

# Close the log entries follow-up

## Summary and Definition of Done

Implement [the log entries follow-up](./spec.md) by sharing immutable DMLS
fixture preparation, bounding the subprocess work in the named CLI tests,
updating the Biscuit Terminal component index, and verifying the public
command contracts on the tree containing the finished event-templates fix.

- The DMLS tests use separate installed copies, workspaces, and sessions.
  Identical bundle inputs share prepared fixture files across nextest
  processes. The state-descriptor format has its own fixture, and the
  installed-bundle controls still exercise discovery and resolution.
- The CLI tests retain their inputs, assertions, controls, deadlines, and
  tiers. The follow-up records process counts and bounded native Windows
  measurements for the modified groups and the split cases from the earlier
  feature.
- Named L1 tests cover each public command check, including its exit status,
  diagnostic stream and grade, lifecycle identity where applicable, and
  dispatch evidence for the two refused effects. A source audit accounts
  for the classification migration lookup.
- The component index explains layout, style, and plain Markdown output and
  links to the terminal trait source and the Renderable guide. The links and
  wording are checked in rendered output.
- Darkmatter and Claudine pass their final Linux `just test` and `just lint`
  runs. The five required native Windows L1 packages pass on the same source
  tree, with explicit passes for the historical cases. The implementation
  log accounts for every required timing, the macOS run or specific blocker,
  and all six pending rows from the earlier review.

### Refreshed on 2026-12-08 against the finished event-templates fix

`2026-12-05-event-templates-own-their-messages` finished after this plan was
written (its Phase 6 and five review cycles are in the tree). Its slow-test
repairs changed three of the test modules this plan restructures.

| Change in the tree | Effect on this plan |
| --- | --- |
| The dependency's `implementation-log.md` records Phase 6 and its spec is `implemented: true`. | The dependency rule no longer says the fix is in progress or that its log ends at Phase 5. Phases 1 through 3 all run on the finished source. |
| `darkmatter/cli/tests/l1/compose_after_initialize.rs` already generates a module per construct and one test per mutation (`set`, `create_file`, …), guarded by `every_mutation_has_a_generated_test_for_every_construct`. Each test still loops over both file states: four launches. | The Darkmatter subprocess rule now describes only the remaining split by file state, keeps the guard, and corrects the launch counts. |
| `darkmatter/cli/tests/l1/supplied_section_recovery.rs` already generates one test per route, section, and setter for `recovered_once` and `denied_after_composition` (`key_flag_tests!`), guarded by `every_key_and_flag_has_a_generated_test`. The denial rows still loop over both stop causes, and every recovery row still runs the empty `--set` control. | The same rule now names only the stop-cause split and the control hoist as remaining. The dependency spent one attempt on these two modules, so this pass is the second and last. |
| The macOS rig's `just: command not found` failure was fixed on 2026-12-07 (`.claude/skills/os/build-hosts.md`). | The macOS task treats the direct SSH run as a fallback if the failure recurs. |

Not changed here, because each needs the author's decision:

- **`initialize_state_matrix.rs` is already split.** `matrix!` generates a
  module per row with `with_the_old_file` and `with_the_new_file`, the eight
  assigned cases are one test each under
  `an_assigned_value_is_judged_at_launch` with the guard
  `every_case_has_exactly_one_test`, the branch test is split into
  `a_real_preflight_report_judges_the_inputs_initialize_left` and
  `a_real_sequence_launches_when_initialize_assigns_the_required_input`, and
  no `std::thread::scope` remains. The dependency's reviews record two
  attempts for this module, the second marked last. The "Bound Claudine
  subprocess work" rule and the attempt count in "Use existing timing
  evidence" still describe the earlier file.
- **The two `dry_run_body_mode` cases are unsplit, and the dependency's
  reviews list both under an exhausted shared process-work budget** (two
  attempts on the per-process cost of `claudine`). Whether the split in
  "Bound dry-run body work" is a new cause or a third attempt on that one is
  not settled by this plan or its spec.

## Phase 1 — Repair fixtures and the component index

### Necessary Rules

- **Dependency and scope.** `2026-12-05-event-templates-own-their-messages`
  is implemented on the session worktree: its `implementation-log.md` records
  Phase 6 and its review cycles have run. Phase 1 changes are developed on
  that finished source, Phase 2 pins the contracts on it, and Phase 3 tests
  the integrated result. Use the December 6
  command results described in spec section 4 as the behavior baseline.
  This is test, verification, and component-index work. Correct regressions
  in the specified public contracts at their owning command or policy
  boundary. Template migration, editor and caller schemas, real-terminal
  tests, CI scheduling, and workflow tooling belong to their existing work.
  No product ruling, spike, or input robustness matrix is required. Spec
  sections 1 and 2 already identify the measured causes and this plan changes
  no file-format reader.
- **Share installed bundle staging.** In
  `darkmatter/dmls/tests/l1/claudine_schema_discovery.rs`, keep `Fixture::new`
  and `Fixture::with_sequence_states` as the default entry points. Extract
  bundle construction from `Fixture::install` into private
  `claudine_bundle(states: bool)` and `write_bundle(dir: &Path, states: bool)`
  helpers, with `write_bundle` using `Bundle::files_with_manifest` and
  appending the existing descriptor before writing the manifest once. Use
  the same installer for fresh and cached paths. Share the generated
  manifest with member digests and the immutable member files. Keep
  `.darkmatter.yaml`, repository skeleton, home, and documents in each
  test's workspace. `claudine_schema_key_parity::{published,
  assert_referenced_role_parity}` and discovery's `editor_answers_at` gain
  reuse through the existing constructors.
- **Preserve real loads.** Copy the installed files into each private
  `repo/.claudine` using ordinary file copies. Use a private
  `Fixture::install_fresh(workspace: &Path)` constructor for
  `a_misspelled_long_form_key_is_reported_under_start_without_a_schema_pointer`
  and `the_effective_schema_in_the_repository_is_the_registered_bundle`.
  The first exercises discovery from scratch and the second asserts
  dependency paths under its own bundle. Other installation, edited-member,
  and reload fixtures keep their local builders, including
  `registered_host_editor_agreement`, `host_catalog_reload`, and
  `current_members`. State-descriptor tests still edit private documents.
  DMLS `HostPreparation::run` in `darkmatter/dmls/src/overlay/hosts.rs`
  passively loads registrations and records real file paths for watches and
  dependencies. In `darkmatter/lib/src/config/registration.rs`, the ahead-of-time
  payload callback is exposed by `load_embedded` with virtual origins.
  The installed `load_verified` path resolves against the private
  registration. Preserve that per-session schema preparation and record its
  remaining cost. The native sample measures the cost of retaining a real
  load with shared fixture staging, including the cost of copying members.
- **Publish a complete bundle.** Add private `prepared_bundle(states: bool) ->
  PathBuf` in the same discovery test module. Follow the directory publication
  pattern in `worktree/cli/tests/remove.rs::template`. Place the cache beside
  the current test executable under `dmls-claudine-bundle-fixtures`. Key it
  with the existing `biscuit_hash::xx_hash_bytes` over a length-prefixed
  encoding of the staging layout version, host, version, format, lifecycle
  member path, ordered source names and bytes, and the exact descriptor text
  for format 4. Reuse the descriptor text for keying and writing. The source
  imports are relative to the copied members and the live loader supplies
  the private resolution context, so the staged bytes have no workspace,
  home, or absolute resolution input. A new key rebuilds the fixture. Use
  a per-key file opened for reading and writing without truncation. Acquire
  its lock and check again for the published directory, then build
  with `tempfile::tempdir_in` under the same parent, and publish by directory
  rename. Only a completed directory is eligible for reuse. Copy from it
  without hard links. Keep old keys until normal build-artifact cleanup.
  `darkmatter/dmls/Cargo.toml` already provides `biscuit-hash` and
  `tempfile`. The pinned toolchain provides `std::fs::File::lock`.
- **Bound Claudine subprocess work.** In
  `claudine/cli/tests/l1/initialize_state_matrix.rs`, expand `matrix!`
  into a module per existing row with tests named `old_present` and
  `new_present`. Each calls `assert_row` once, with one dry and one live
  CLI invocation in independent fixtures. The live verdict is the oracle
  for the dry run and warrants its own invocation. Schedule the eight
  `assigned_cases` rows under `assigned_at_launch`, using each fixture
  name with underscores and one dry and live pair per test. Split the
  two branches under
  `a_real_preflight_report_judges_the_inputs_initialize_left` into
  `skipped_branch_refuses` and `taken_branch_launches`.
  Remove the three inner `std::thread::scope` uses. The current matrix
  launches four CLI processes per test, assigned batches launch eight,
  and the two branch controls launch one each. Reuse `staged` and keep
  the fake executable and marker in each invocation's private fixture.
- **Bound dry-run body work.** In
  `claudine/cli/tests/l1/dry_run_body_mode.rs`, split only the historical
  `rejected_standalone_task_group_does_not_register` row into
  `rejected_standalone_task_group_live_refuses` and
  `rejected_standalone_task_group_dry_does_not_register`. Hoist the common
  input into a local fixture helper and share the existing live assertion
  and dry assertion logic with `registration_admission_coded`. The live
  path asserts the primary cause and an absent launch marker. The dry report asserts
  registrations, trail, and property from a different command. Use one
  parsed dry report for all the dry assertions. Split
  `selection_data_on_containers_points_to_the_child_prompt` and its corrected
  input into that named test and
  `selection_data_in_child_prompt_overrides_is_accepted`. Stage each final
  set of input files directly via one fixture builder, eliminating the
  second round of rewrites. Each test spawns once. The warning and clean
  graphs have different inputs and expected exit statuses.
- **Bound Darkmatter subprocess work.** In
  `darkmatter/cli/tests/l1/compose_after_initialize.rs`, `constructs!`
  already generates a module per construct and, through `mutation_rows!`,
  one test per mutation. Finish the split so each module has one named
  test per mutation and file-presence pair, and keep
  `every_mutation_has_a_generated_test_for_every_construct` covering every
  generated row. Keep the default and allowed
  runs per pair in separate fixtures, as `RewriteOwnFrontmatter`,
  `CreateFile`, and `AppendToFile` can mutate their inputs. A generated
  test runs four CLI invocations today (two file states, each with a
  default and an allowed run). A scheduled case runs two.
  In `supplied_section_recovery.rs`, `key_flag_tests!` already splits
  `recovered_once` and `denied_after_composition` by route, section, and
  setter. Split `denied_after_composition` further by stop cause, which it
  still loops over, and keep `every_key_and_flag_has_a_generated_test`
  covering every generated row. Use a single named empty-`--set` control per
  route and section, because both setter rows currently issue identical
  arguments for that check. The `--state` existing-target control stays
  with its row. Keep JSON and plain executions for assertions specific to
  the output, and one positive control per denial input. The dependency
  spent one attempt on these two modules (one test per row, Windows slowest
  1.745 s afterward), so this pass is the second and last for them. These are the
  largest nested subprocess loops in the two modules identified in Phase 4
  of the dependency. The already-split depth-four and child policy-stop
  cases only need final timing evidence.
- **Use existing timing evidence.** Counting the dependency's documented
  attempts, general DMLS session startup is at two and closed for tuning.
  Bundle staging gets one repair. The two named dry-run body cases get one
  repair after the dependency's timed investigation. The other two CLI
  module groups get one bounded restructuring pass. Preserve every outcome
  and run one focused native Windows sample after each repair. Finish
  timing with the correctness suites and the required isolated reruns.
  Document cases still slow and their causes with the evidence available.
  Spec section 1 and `.claude/skills/rust-testing/test-speed.md` establish
  the 5 s threshold, loaded-host rule, and two-attempt ceiling. The Phase 4
  and Phase 5 records supply prior results and justify omitting a new
  before-run or wider profiling exercise.
- **Use the public invocation and existing dispatch seams.** Put the new
  interpolation selector assertions in
  `darkmatter/cli/tests/l1/user_event_occurrences.rs`, whose
  `handler_record` already compares the captured event to JSON. Use
  `ordinary_warning_events` for CLI ICMP classification and the library's
  `markdown::compose::tests::icmp` for a counted probe. Use
  `claudine/cli/tests/l1/restored_events.rs` for the provider conflict.
  `IcmpAuthority::run` uses the injected probe transport for allowed calls,
  and the fake Goose binary records `PROVIDER_MARKER` on entry, so both
  tests can establish the dispatch outcome independently of wording.
  Keep the retired selector refusal and per-file schema output as
  independent command contracts, as spec section 4 requires.
- **Keep the crosswalk in policy.** Verify `replacement` in
  `PolicyCommand::deny_codes`, `ResolvedPolicy::{resolve,recovers}`, and
  `BlockingPolicy::blocks`. The planning search found those four
  production call sites and no direct consumer of `CROSSWALK` outside its
  own lookup. The captured and typed classification sources are named in
  the audit task. Update the audit against the integrated tree.
- **Describe rendering by target.** Replace the introduction in
  `biscuit-terminal/docs/components/index.md` with a standalone explanation
  and repository-root links to
  `biscuit-terminal/lib/src/components/renderable.rs` and
  `renderable/docs/layout-and-style.md`. Name `TerminalRenderable`, its
  capability-aware `render`, optimistic `render_optimistic`, and newline
  handling in `display`. The trait's own docs list these entry points.
  Describe block geometry (margins, padding, width and caps, alignment,
  wrapping) and paint (foreground and background, borders, text styling).
  Terminal translates supported properties to cells and terminal styling.
  Browser uses CSS. The guide records target limits, such as terminal
  capability fallbacks and the Browser alignment rule for a capped box.
  Plain Markdown preserves headings, lists, links, and other structural
  content while omitting layout and style attributes, as the guide's
  Markdown sections specify. The edit is scoped to the introduction.
  The historical matrix stays with the original feature.

### Wave 1 — Independent source changes

- [x] DMLS bundle staging
  - Implement the two-format staging cache and private copies. Exercise
    `Fixture::new`, `Fixture::with_sequence_states`, and
    `Fixture::install_fresh` through the existing modules.
  - Add one fixture regression case that proves a repeat selects the same
    complete directory, editing a copied member leaves the other copy and
    cache intact, and the two formats produce separate keys with the
    descriptor present only in format 4. Exercise the existing cold
    publication race with a focused nextest run selecting multiple cases
    from each format. Preserve the module's existing `include_str!` inputs
    and the no-Claudine-dependency check.
- [x] Claudine process cases
  - Implement the splits in `initialize_state_matrix.rs` and
    `dry_run_body_mode.rs`. Record the old and new number of invocations
    per scheduled case and the retained assertions for the two named
    dry-run cases. Preserve `assert_collision_guidance` and its
    hyphen-joined line-wrap coverage from the dependency.
- [x] Darkmatter process cases
  - Implement the scheduled rows in `compose_after_initialize.rs` and
    `supplied_section_recovery.rs`. Record old and new invocation counts
    for each changed loop. Carry forward the original matrix dimensions
    and compare the new rows against the original cells, including
    assigned and authored controls, JSON and plain output, and draft
    document mutations.
- [x] Component index introduction
  - Apply the wording and two link targets from the rendering rule. From
    the repository root, run
    `md compose biscuit-terminal/docs/components/index.md --output markdown | md render - --output html`
    with pipeline failure propagation. Inspect the two new anchor
    targets and text and check that both resolve to the named repository
    files. Record the command and result. Verify the introduction has no
    feature reference or multi-level climb and that the component table
    and diagram section retain their existing entries.

### Wave 2 — Focused checks and samples

- [x] Fixture smoke checks
  - Run `just test-slice` from Darkmatter with
    `package(darkmatter-lsp) & (test(/^claudine_schema_discovery::/) | test(/^claudine_schema_key_parity::/))`
    and with
    `package(darkmatter-cli) & (test(/^compose_after_initialize::/) | test(/^supplied_section_recovery::/))`.
    From Claudine, run the `initialize_state_matrix` and
    `dry_run_body_mode` modules in separate `package(claudine-cli)` slices.
    Run slices sequentially on a host. Preserve the selected names and
    confirm the fake-provider fixtures execute.
- [x] Native timing samples
  - From the root run `just cross-check <package> --os windows` with these
    name fragments per package, sequentially on the native rig.
    - `darkmatter-lsp`: `a_catalog_root_keeps_its_open_data`,
      `markdown_states_map_observation`,
      `the_effective_schema_in_the_repository_is_the_registered_bundle`.
    - `claudine-cli`: `initialize_state_matrix::inline_file_after_a_set::`,
      `rejected_standalone_task_group_`, `selection_data_on_containers_points_to_the_child_prompt`,
      `selection_data_in_child_prompt_overrides_is_accepted`.
    - `darkmatter-cli`: `compose_after_initialize::a_file_directive_reads_the_post_initialize_target::set_`,
      `supplied_section_recovery::ordinary_supplied_section_recovery_is_one_row::prologue_`,
      `supplied_section_recovery::lifecycle_denial_keeps_one_supplied_section_row::prologue_`.
  - Use `set_old_present` and `set_new_present` as the two representative
    Darkmatter construct test names. Under each supplied-recovery entry's
    module, use names starting with the section, followed by setter and stop
    cause where applicable. Record actual PASS lines, host load, and before
    figures from spec section 1 and its referenced records. Label timings
    for split cases as noncomparable to the old aggregate. Record a missing
    test row as missing timing evidence.

## Phase 2 — Pin the public contracts

Use the completed dependency tree before running this phase's coverage. All
test file paths in the first task are under `darkmatter/cli/tests/l1/`.

### Wave 3 — Independent contract coverage

- [x] Darkmatter command contracts
  - **Interpolation and lifecycle.** In `user_event_occurrences.rs`, add
    `an_undefined_variable_is_one_json_warning` using a plain
    `Hello {{ nmae }}` document and `--output json`. Assert exit 0,
    empty stderr, one diagnostic with code `interpolate/undefined-untyped`,
    severity `warn`, type `interpolate`, subtype `undefined-untyped`, and
    array-valued `trail` and `related`. Add
    `deny_all_preserves_the_undefined_variable_json_warning` with that
    same plain document and shape assertions plus `--deny all`. Assert
    exit 1, empty stderr, and `document: null`. Assert these same results
    in the existing handler case
    `a_policy_stop_retains_the_json_envelope_and_warning_grade`.
    Keep `handler_record`'s exact diagnostic comparison. Assert exactly one
    failed-stage `clock=` and `event:failed` entry, and compare the code and
    timestamp text recorded by `info` to the same diagnostic's `code` and
    `at` as emitted in that invocation. Update
    `a_warning_allows_composed_but_a_policy_stop_runs_failed_and_finalize_once`
    to run a JSON warning-only companion using its handler fixture and
    assert no `failed` stage. The existing human route continues to prove
    dispatch order.
  - **Selectors.** Add `exact_interpolation_selector_keeps_warning_grade`
    and `retired_interpolation_selector_is_refused` in
    `user_event_occurrences.rs` using the plain warning fixture. The
    registered selector exits 1 on JSON stdout with one warning and empty
    stderr. The retired `dm.expression.undeclared_property` selector exits
    2 and names the unknown identifier on stderr. Keep the condition-site
    control `exact_site_selector_preserves_the_other_undefined_site`.
    `args/policy.rs::PolicyCommand::deny_codes` exposes replacement codes
    to the parser. The crosswalk entry for the retired selector supplies
    classified codes for mapping stored producer verdicts.
  - **Inclusion and hyperlink.** Use
    `ordinary_warning_events::unknown_file_option_keeps_its_included_text`
    and `exact_deny_reaches_the_same_classified_warning_and_handler`. They
    already assert child content, the `directive/invalid-option` warning,
    and the exit-1 denial. In
    `compose_missing_target_recovery::an_absent_link_target_recovers_under_its_allowance`,
    add a no-allow JSON invocation of the same `[x](./gone.md)` fixture,
    asserting exit 1 and `link/missing-file`. The allowed run asserts exit
    0 and retains the label and `./gone.md` target. Use the existing report
    runner and preserve the ordinary and lifecycle positive controls.
  - **Timestamp.** In `user_event_timestamps.rs`, strengthen
    `timestamp_opt_in_changes_only_human_entries` to match the
    `■ Warning:` heading with local `HH:MM:SS ±HH:MM` in plain
    `md --timestamps compose doc.md --output markdown` stderr. Preserve
    `timestamps_leave_a_parsed_data_failure_on_stdout_only`, which compares
    parsed JSON between invocations after removing only the per-run `at`.
    In `user_event_occurrences.rs`, use explicit Markdown output and the
    existing `assert_header_time` in the deny-all human test. It parses
    `err.at` as RFC 3339, converts to local time with its offset, and
    compares to the header from that invocation.
  - **Schema result.** Extend
    `schema_validate::schema_validate_json_format_reports_problems` with a
    sibling named `schema_validate_json_type_problem_keeps_per_file_fields`.
    Keep the missing-property control and add the `count: hello` document
    declaring `count: number(required)`. Use `failing_json_run` and
    `common::schema_validate_record` to assert exit 1, empty stderr, the
    per-file problem's `kind: type`, `path: /count`, `line: 2`,
    `column: 8`, and nonempty `message`. Put `count: hello` before
    `$schema` on the second line, matching the existing compose fixture.
    Reuse
    `compose_data_output::schema_and_parse_failures_are_located_in_the_frontmatter`
    for the same type mismatch as a classified `parameters/invalid-type`
    diagnostic. The schema CLI's `kind_str` maps `ValidationProblemKind::Type`
    to `type`. The two output commands have distinct serializers.
- [x] Effect refusal evidence
  - **Ping.** Extend
    `darkmatter/cli/tests/l1/ordinary_warning_events.rs::unapproved_ping_keeps_its_null_result_and_remedy`
    with the spec's `10.99.1.5` input and
    `detail.reason == "icmp_not_granted"`. Keep the isolated fixture with
    no host grant, warning count and grade, typed null consequence, and
    empty interpolation between the delimiters. Keep the ungranted-CIDR
    control in `compose_icmp.rs`. In
    `darkmatter/lib/src/markdown/compose/tests/icmp.rs`, add a separate
    no-grant case `an_empty_grant_sends_no_ping` using the same target
    and the existing `options` and `ScriptedProbe` setup. Assert the probe
    log is empty, the body renders the null result, and the warning occurs
    once. The existing `a_granted_ping_resolves_through_the_pipeline`
    test is the dispatch positive control. The no-grant branch of
    `IcmpAuthority::run` supplies the typed reason before transport.
  - **Provider conflict.** Extend
    `claudine/cli/tests/l1/restored_events.rs::selection_conflict_uses_the_active_entry`
    at the live `compose --model` row to use the spec's `one` and
    `model=two` values. Preserve the isolated readable prompt and the
    `test-fixtures` fake Goose provider. Make Goose the prompt's agent so
    it is launchable independently of the conflict, and check empty
    stdout and exactly one classified stderr header in the live row.
    The existing exit-2, exact marker/title/code, absent launch marker, and
    dry-run JSON assertions continue to cover the normal and alternate
    routes. The final Claudine L1 recipes enable `test-fixtures`.
- [x] Migration lookup audit
  - Search all tracked and untracked Rust source in the final worktree for
    `CROSSWALK`, `user_events::migration`, and `replacement`. Resolve
    qualified references, alias imports, glob imports, and re-exports to
    `darkmatter/lib/src/user_events/migration.rs`. Record that the defining
    table is only read by `replacement` and enumerate each production
    consumer by symbol. The planning trace found
    `darkmatter/cli/src/args/policy.rs` in
    `PolicyCommand::deny_codes`, `ResolvedPolicy::resolve`, and
    `ResolvedPolicy::recovers`, and
    `darkmatter/lib/src/markdown/compose/policy.rs::BlockingPolicy::blocks`.
    Filter test-only references and the unrelated configuration migration
    module by their actual definitions.
  - Trace classification from the captured event or typed facts through
    the public cases. Record the inputs to
    `UndefinedValue::occurrence` and `document_reference::attach`
    in `darkmatter/lib/src/user_events/`,
    `RestoredDiagnostic::{new,from_captured_snapshot}` in
    `claudine/lib/src/diagnostics/restored.rs`, and
    `document_entries_text_with_timestamps` in
    `darkmatter/cli/src/output/mod.rs`. A production classification
    lookup outside the named policy boundary is a regression. Route that
    site through its captured classification or typed producer, and use
    the existing public case covering its boundary before final suites.

### Contract checkpoint

- [x] Focused contract runs
  - From Darkmatter use `just test-slice` for
    `user_event_occurrences`, `user_event_timestamps`,
    `ordinary_warning_events`, `compose_missing_target_recovery`,
    `compose_icmp`, `compose_data_output`, and `schema_validate`. Run one
    slice per module with `package(darkmatter-cli)` and the anchored
    module filter. Run
    `package(darkmatter) & test(/markdown::compose::tests::icmp::/)`
    separately. From Claudine use
    `package(claudine-cli) & test(/^restored_events::/)`.
  - Run focused native Windows slices for
    `user_event_occurrences::a_policy_stop_retains_the_json_envelope_and_warning_grade`,
    `user_event_timestamps::timestamp_opt_in_changes_only_human_entries`,
    `restored_events::selection_conflict_uses_the_active_entry`, and
    `ac6_an_ungranted_ping_warns_once_and_sends_nothing` plus
    `an_empty_grant_sends_no_ping`, grouped by owning package.
    Use the captured exit, stream, and event assertions to fix any
    drift within these contracts. Preserve production semantics by
    correcting the route that loses them and rerun the focused check.
    Record each section 4 row with the full name of the executing test
    or the audit result.

## Phase 3 — Verify the integrated tree and close the record

Use the OS skill's build-host and macOS procedures. Record the tested source
tree for each result. An uncommitted worktree produces a synthetic test
revision in `cross-check`. Compare its tested tree to the source under
verification. Reuse passing evidence only with a matching tree, platform,
package, features, tier, and complete selection at the requested scope.
Run the native rig serially. Use SSH with `BatchMode=yes` for diagnostic
and fallback commands.

### Wave 4 — Independent platform checks

- [x] Linux final gates
  - From each of `darkmatter/` and `claudine/`, run
    `just test --no-fail-fast` and `just lint` on the final source.
    Serialize local build recipes. Preserve totals, test names,
    timestamps, and logs, and sample host load and core count.
    Use the two full L1 runs as the Linux in-package timing evidence.
- [x] Native Windows suites
  - From the repository root, run `just cross-check <package> --os windows`
    for `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`,
    and `claudine-cli`. Record the tested tree and revision, package
    totals, expected and executed L1 selections, PASS lines or completed
    JUnit records, and host load. The runner's `--no-tests=pass` makes the
    report and count checks necessary.
  - Require explicit passes for the nine section 2 historical failure names
    and
    `launch_refusal_blocks::sequence_tasks::a_provider_tail_mismatch_decided_at_launch_names_the_task`.
    Confirm final passes for the eight Claudine line-wrap cases identified
    by the Phase 4 name patterns and the current `ordered_collisions!`
    entries in `dry_run_body_mode`:
    `competing_groups_without_registration`,
    `competing_groups_with_chained_registration`,
    `same_group_keeps_deferred_and_immediate_targets`,
    `same_group_keeps_two_immediate_targets`,
    `same_group_keeps_two_deferred_targets`,
    `registration_between_competing_groups`,
    `referenced_group_conflict_precedes_competing_group`, and
    `referenced_sequence_preserves_conflict_order`.
    Require explicit passes and durations for
    `claudine_schema_bundle::depth_four_sequence_controls_and_defects_are_located`,
    `claudine_schema_bundle::depth_four_group_controls_and_defects_are_located`,
    `finding_identity_matrix::recoveries_before_a_childs_own_policy_stop::human_reports`,
    and its `lifecycle_reports` peer.
  - For a failed assertion or timeout, capture the test and output,
    reproduce by name, fix the cause, verify the focused rerun, and rerun
    the required package scope on the updated tree. Refresh other required
    evidence that the tree change invalidates. For a runner or tool failure,
    use the documented recovery for the specific failure and retry the
    required command. Record remaining unavailable runs as missing evidence,
    distinct from a test that executed and failed. WSL2 keeps its normal
    evidence path and is a separate environment.
- [x] macOS focused evidence
  - Reuse qualifying final-tree macOS evidence covering the changed tests.
    Otherwise, from the root use `just cross-check <package> --os macos`
    on the configured host for the modified test modules in
    `darkmatter-lsp`, `darkmatter-cli`, `darkmatter`, and
    `claudine-cli`. Use the Phase 1 and Phase 2 module selections,
    including the added schema validation and retired selector cases.
  - The rig's `just: command not found` failure was fixed on 2026-12-07.
    If a leg still stops with it, recover on the staged host
    checkout by using the OS skill's direct SSH command with
    `PATH=/opt/homebrew/bin:$HOME/.cargo/bin:$PATH` and
    `cargo nextest run`. Preserve the exact selection and use
    `test-fixtures` for both CLI packages, `effects-instrumentation` for
    DMLS, and `effects-instrumentation,work-counters` for Darkmatter.
    Verify the checkout tree and actual matching test results. Record
    the specific host or tool failure and affected selection when
    evidence remains unavailable.

### Closing checkpoint

- [x] Timing evidence ledger
  - For the final Linux and native Windows suites, enumerate cases at
    or above 5 s using the nextest duration and a full package and test
    name. Record load during each measured run, prior and final durations,
    applicable attempt and change, and any unavailable or noncomparable
    values. Determine load from observed CPU demand versus capacity or
    other heavy jobs. Ordinary-load cases at or above 5 s and loaded-host
    cases at or above 10 s are slow. For every loaded-host case from 5 s
    up to 10 s, run the exact test alone on that host and classify it by
    that result. Use a Linux exact-name `just test-slice` and a native Windows
    `just cross-check <package> --os windows <full-test-name>` for each
    case. Confirm the run executed only the named case. Keep the full
    correctness runs as the in-package measurements.
  - Write separate accounting for fixture assembly versus remaining DMLS
    startup and private registration work, the before and after subprocess
    counts, the prior launch-refusal timing, and the four previously split
    tests. An isolated run under 5 s resolves a loaded result in the
    specified range. Document remaining slow passes with the attempt
    history. Assertion failures, timeouts, and missing required runs
    remain outstanding work.
- [x] Follow-up closure
  - In `./implementation-log.md`, give the outcome for spec sections 1
    through 4, the command-to-test map, the rendered documentation check,
    and the migration audit. Recheck the source audit search on the tree
    used for the final runs. Map the timing and suite evidence to
    `R1-F10` and `R1-F10.44` through `R1-F10.48` individually. The
    earlier feature's `review-1.md` maps those five rows to Darkmatter CLI,
    DMLS, Claudine CLI, depth-four schema cases, and the child policy-stop
    cases, respectively. Preserve that historical record.
  - Mark native Windows evidence passing, failing, or missing by package.
    Set `os-failing: windows` in this follow-up's spec frontmatter for a
    confirmed unresolved Windows test failure and name each failing test
    in the log. A blocked or incomplete run is missing evidence and adds
    no failure marker. Confirm the acceptance criteria against the final
    source tree and list any outstanding result and its exact blocker in
    the log. Leave the follow-up in the active directory for review after
    the final phase.