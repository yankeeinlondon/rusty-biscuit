This spec was implemented in eight phases. Phases 1 through 7 built the
classification, record, templates, and renderer behind the existing public
contract. Phase 8 switched every public reader at once and is where the risk
is: it changed about 1,040 files, 550 of them tests or fixtures, and most of
its time went to migrating existing assertions to the new codes and fields.
Phase 8 is everything after commit `ae1fd0fea` in `biscuit-terminal`,
`darkmatter`, and `claudine`.

The figures below were measured on 2026-12-04, before the phase finished.
Recount them before citing any.

The spec's "Scope boundary for review" section applies: a missing or misnamed
leaf of the classification tree is a finding only when the rules cannot place
a known code.

#### Run the suites once, first

- Run each area's full L1 suite to completion once before reading code:
  `just test --no-fail-fast` in `darkmatter` (about 19,700 tests, 7 minutes)
  and in `claudine` (about 16,600 tests). The implementation ran these with a
  20-failure cap and learned the failures in batches over several hours.
- `just test-slice` holds one lock for the whole host. Sub-agents that each
  run slices wait on each other, so give sub-agents reading work and run the
  slices from one place.

#### 1. Migrated tests still check what they checked

Compare each changed test with its version at `ae1fd0fea`. A changed code or
field name with the same input and the same values checked is a correct
migration. Report these as findings:

- **A removed test with no replacement.** 31 `#[test]` functions were removed
  and 53 added. Account for every removed one: name the test that now covers
  its input, or report it.
  `claudine/lib/src/composition/lifecycle/context/tests.rs` lost 352 lines
  and gained 77.
- **An assertion that now checks less.** Some assertions that pinned message
  text now check only a code and a file name, and several `assert_route`
  expectations in `claudine/cli/tests/l1/dry_run_check.rs` were shortened
  from a phrase such as `` `prompt` child.yaml:5:5 hint: `` to
  `child.yaml:5:5`. For each, say whether the dropped part (the construct
  name, the hint, the position) is still checked somewhere for that input.
- **A normalizer that hides a difference.** Test helpers gained
  `stable_entry_times`, a rewrite of every `at` value to `[TIME]`, and wider
  path normalization. Confirm at least one test per public surface compares
  real `at` values, since the spec requires one occurrence to carry the same
  timestamp to every reader.
- **A changed expected value.** Where a golden file, snapshot, or expected
  count changed, the new value must follow from the spec, not from what the
  code happened to print.

#### 2. Spec requirements the switch could have broken

Check each at the public boundary (the shipped `md` and `claudine`
binaries, lifecycle `err`, and DMLS), with a test that fails when the
behavior is reverted:

- One occurrence reaches the machine report, the lifecycle `err` value, and
  the log entry with the same `at`, `code`, `detail`, and `cause`.
- `--deny all` stops the run with exit status 1 while the event's severity
  stays `warn`.
- A template that fails to compose falls back to the classification as the
  title, keeps the original facts, severity, and run outcome, and does not
  dispatch another lifecycle failure.
- A data output prints one value on stdout and nothing on stderr, spells the
  severity `warn`, and leaves routine notices in their documented shape.
- `err.code` is always a raisable code. `type`, `subtype`, and `kind` are
  derived from it. A cause has no `cause` of its own. `trail` and `related`
  are always lists. An unavailable optional field is omitted.
- A `--deny` selector for a code that was split covers every replacement
  code. Named recoveries such as `missing-hyperlinks` still work. The
  `untyped-map-variables` and `untyped-filter-variables` allowances stay
  separate.
- No retired code or field is reachable from a public output. Sweep the
  outputs of both binaries for `dm.`-prefixed codes and for `err.msg`,
  `source`, `is_transient`, and `is_throttled`. The 14 routine notices the
  spec's inventory excludes are expected to remain.
- DMLS completes and validates the active codes and their detail fields,
  narrows `err.detail` by the guard that proves the code, and treats `err`
  and `err.cause` independently.
- `darkmatter/docs/` and `claudine/docs/` each show how to handle the same
  event in Darkmatter's `failed` and Claudine's `failure`, and no `docs/`
  page names a feature or fix.

#### 3. Classification comes from typed evidence

The repository rule is that every error has a specific registered code and
never lands on a catch-all.

- Search the producers for classification decided by matching message text.
  `user_events::migration::CROSSWALK` is a checked table for migrating
  selectors and must not be read at run time to classify an event.
- List every producer that raises `internal/bug`, `system/network/failed`,
  `command/malformed-url`, `system/file/not-allowed`, or
  `parameters/invalid-value`. For each, say whether the typed error it starts
  from could select a narrower code. Report the ones that could.
- Phase 8 corrected four crosswalk rows written in Phase 7 (to
  `agent/missing`, `command/invalid-value`, `sequence/missing`, and
  `parameters/invalid-value`). Confirm each against the producer's typed
  verdict.

#### 4. Additions made during Phase 8

The implementation added these while fixing what the migration exposed. The
spec does not name them. Judge each against the spec's record and template
rules, and report one that weakens a rule:

- Optional `detail.hint`, `detail.notes`, and `detail.explanation`, and a
  `detail.context` payload on generic wrappers. The spec requires a closed,
  typed `detail` declared by each template; check these are declared and
  typed, and that `detail.context` is not an untyped bag an author must dig
  through.
- Terminal delivery is claimed once per shared occurrence so a provider event
  is not printed twice across a loop boundary. Check that two distinct
  observations with the same facts both print.
- An aggregate schema report takes its classification from the first problem
  and keeps the rest. Check an author can still tell the problems apart
  through `err.*`.
- Selected-template preparation is cached lazily at run time, because
  preparing the whole catalog cost about 1.3 seconds per classified CLI
  event. Check that the lazy result equals the full catalog's for every
  template, and measure a cold classified `md compose`.
- The renderer corpus and the gallery golden moved to
  `darkmatter/lib/tests/fixtures/`. Check no test still reads a file under a
  feature or fix directory.

Also read the ten `decisions-for-review` entries in the implementation log's
frontmatter. Decisions 7 (`detail.context`), 9 (codes for command-line
duration and timeout refusals), and 10 (union-validation refusals as
`parameters/invalid-value`) fix public names, so they are the ones most
likely to need the author.

#### 5. Records and platforms

- The implementation log is about 3,700 lines and reports gate results at
  several points. Treat the numbers as claims and rely on your own run.
- The `darkmatter` skill's `SKILL.md` gained a very long table row for user
  events. Detail belongs in a topic file, with a short row pointing to it.
- Phase 8 was verified on Linux only. Read the changed path handling and
  process spawning for macOS and Windows differences, using the `os` skill.
  Do not start a CI run to find out.

#### 6. Windows failures the implementation did not see

The implementation log says the Windows functional checks passed. It ran only
selected tests there. The author ran the whole Darkmatter L1 suite on native
Windows against this branch on 2026-12-04: 19,586 tests, 9 failed, 199 slow
(the host was heavily loaded, so judge the slow tests separately).

Treat each failure as a finding unless you can show it also fails on `main`:

- `darkmatter::l1 declined_path_transclusion::fail_fast_surfaces_the_declined_child_link_as_an_error`
- `darkmatter::l1 findings::reported_codes::pending_section_target`
- `darkmatter::l1 findings::reported_codes::remote_needs_approval`
- `darkmatter::l1 findings::reported_codes::transclusion_failure`
- `darkmatter::l1 findings_portable_paths::windows::a_drive_letter_absolute_reference_is_slash_data_and_relative_for_a_person`
- `darkmatter-cli::l1 compose_combined_report::notes_md_json_carries_both_findings_in_one_envelope`
- `darkmatter-cli::l1 schema_validate_baseline_selection::a_broken_baseline_is_one_coded_entry_on_stderr`
- `darkmatter-lsp::l1 claudine_editor_parity::the_cli_accepted_depth3_raises_no_schema_diagnostic`
- `darkmatter-lsp::l1 recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics`

Biscuit Terminal passed on Windows. Claudine on Windows has not been run in
full. Use the `os` skill to reach a Windows host, run each area once to
completion there, and fix from that list; do not rerun the suite per fix.
