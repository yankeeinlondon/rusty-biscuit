---
kind: fix
created: 2026-12-06
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
review-iterations: 0
implemented: false
depends-on:
- 2026-12-05-event-templates-own-their-messages
related:
- 2026-11-30-log-entries
- 2026-12-05-event-templates-own-their-messages
$schema:
  status: |-
    enum(
        draft-spec,
        finalized-spec,
        planned,
        implemented,
        review-findings,
        human-in-the-loop,
        completed,
        on-hold,
        abandoned
    ) -> an indicator of progress for this specification
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed-by: string -> the agent and model used in the spec review
  reviewed-on: date -> the date the spec was reviewed
  review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented-by: string -> the agent who implemented the plan
ready: false
human-review: false
open-rulings: []
---

# Log entries: the work left after its first review

`2026-11-30-log-entries` is being closed without a second review. This spec
holds the part of it that is still open and that
`2026-12-05-event-templates-own-their-messages` does not do. It is small on
purpose: one test-speed repair, one platform run, one documentation link, and
a fixed list of checks that takes minutes to run.

## Why log-entries is closed here

- Review 1 of log-entries (2026-12-04) reported 12 high and 2 low findings.
  Its repair was committed on 2026-12-05 (`7c8c77870`, `c4e2c620d`). The
  repair ledger in that review has 625 rows: 557 fixed, 1 already fixed, 61
  clean, 6 pending. All six pending rows belong to one finding, R1-F10
  (Windows test timing).
- The repair never wrote its closing record, and no second review ran.
- The implementation and the review each took more than a day. A second
  review would spend most of that time on code that
  `2026-12-05-event-templates-own-their-messages` is rewriting: the templates,
  every producer's `detail`, snapshot restoration, the nested editor schemas,
  the remedy assertions, and the error documentation (findings F2, F3, F4,
  F5, F6, F8, and F11, and parts of F1 and F7).

What that fix leaves alone is listed below. Each item says what is true today
and what done looks like.

## Limits on this work

These limits are requirements. They exist because the previous runs were too
long.

- No review of the log-entries design, its classification tree, or its
  templates. A defect found outside the four items below is fixed if it takes
  minutes, and otherwise reported in the implementation log.
- Each package's full L1 suite runs at most once per operating system, after
  the last source change. Work between those runs uses `just test-slice`.
- No new CI cell, matrix entry, or gate.
- Items 2 and 4 are checked on the tree that contains the finished
  event-templates fix, because that fix changes the code they exercise. Item
  3 and the repairs in item 1 do not wait for it; item 1's list of tests
  that are still slow comes from item 2's run.

## 1. Slow L1 tests on native Windows

This is log-entries finding R1-F10, which is still open. An L1 test that
takes five seconds or more is slow. Three groups are slow on native Windows.

| Group | Windows evidence | Cause |
| --- | --- | --- |
| `darkmatter-lsp::l1` tests that start a language server (the `claudine_*`, `current_member_diagnostics`, and `registered_error_codes` modules) | 152 tests at or above 5 s, maximum 7.774 s, in the log-entries baseline (R1-F10.45); 59 tests, up to 8.49 s, in the event-templates Phase 4 cross-check | 41 of them (`claudine_schema_discovery::*`, 35 tests, and `claudine_schema_key_parity::*`, 6 tests) each start a server that prepares the installed Claudine bundle from source; the rest is server startup |
| `claudine-cli::l1` tests that spawn `claudine` several times | 76 tests at 5.0 to 6.48 s in the Phase 4 cross-check, 20 of them in `initialize_state_matrix` and 4 in `dry_run_body_mode`; run as one module, 7 of the 129 `dry_run_body_mode` tests took 5.0 to 5.68 s. The only whole-package figure in log-entries (R1-F10.46) was taken at 100 percent processor load | process spawns; no repair has been tried |
| `darkmatter-cli::l1` tests that spawn `md` several times | the depth-four batch and occurrence-matrix cases (R1-F10.47 and R1-F10.48) took 5.03 s and 5.07 s at four workers, 4.40 s and 4.58 s alone, and were split into smaller tests that have not been timed on Windows; the Phase 4 cross-check recorded 4 slow tests, up to 5.48 s, in `compose_after_initialize` and `supplied_section_recovery` | process spawns |

**Linux needs no repair.** The event-templates Phase 5 run recorded the 41
DMLS tests at 5.0 to 9.1 s and two `dry_run_body_mode` tests at 5.01 s and
5.65 s, while the host's load average was 10 to 22. Alone they take 3.0 to
3.5 s. Under the loaded-run rule in
`.claude/skills/rust-testing/test-speed.md`, a test between 5 and 10 s in a
loaded run is slow only if it is also 5 s or longer alone, so these pass.
The same DMLS group was slow at earlier commits (54 tests, up to 11.7 s), so
its cost is in the fixture and not in a recent change.

**Required.** The repository's rule applies as written: at most two attempts
for a group of slow tests that share one cause, then report and move on.

- **Claudine bundle (one cause).** The 41 DMLS tests prepare the Claudine
  bundle once and share the result, instead of once per test. Every test
  keeps its own assertions and its own server session; only the prepared
  bundle is shared. A test that changes the bundle keeps a private copy.
- **Server startup.** The event-templates fix already made two attempts on
  it and reverted both. Make no further attempt; report what remains slow.
- **Process spawns in `claudine-cli` and in `darkmatter-cli` (one cause
  each).** Reduce the number of processes a test starts, or split the test,
  keeping every input and every assertion.
- No deadline is raised, no retry is added, and no test is removed, ignored,
  or moved to another tier.
- Time each attempt on the Windows rig with a narrow slice, not a package
  run. The complete run is item 2's.

**Done when** the 41 tests share one prepared bundle, each cause above has
had its attempts, and the implementation log lists every test that is still
at or above five seconds in item 2's Windows run: its name, its time before
and after, alone and in the package run, and what each attempt changed. A
test that is still slow after its attempts does not block this spec.

## 2. A complete Windows run on record

Log-entries carries `os-failing: windows`. Three things were never recorded.

- **Claudine CLI has no complete native Windows L1 run.** The log-entries
  implementation ran selected tests there. Its only whole-package measurement
  was taken at 100 percent processor load and recorded 843 tests at or above
  five seconds (maximum 9.856 s), which says nothing about an idle rig.
- **Nine Darkmatter tests failed on native Windows on 2026-12-04.** They were
  added to the log-entries review brief after review 1 was written, so the
  review never looked at them. The event-templates fix later recorded complete
  Windows passes for `darkmatter`, `darkmatter-cli`, and `darkmatter-lsp`,
  which contain all nine, but nobody recorded the nine by name.
- **macOS** was not run by either spec's implementation.

The nine tests:

- `darkmatter::l1 declined_path_transclusion::fail_fast_surfaces_the_declined_child_link_as_an_error`
- `darkmatter::l1 findings::reported_codes::pending_section_target`
- `darkmatter::l1 findings::reported_codes::remote_needs_approval`
- `darkmatter::l1 findings::reported_codes::transclusion_failure`
- `darkmatter::l1 findings_portable_paths::windows::a_drive_letter_absolute_reference_is_slash_data_and_relative_for_a_person`
- `darkmatter-cli::l1 compose_combined_report::notes_md_json_carries_both_findings_in_one_envelope`
- `darkmatter-cli::l1 schema_validate_baseline_selection::a_broken_baseline_is_one_coded_entry_on_stderr`
- `darkmatter-lsp::l1 claudine_editor_parity::the_cli_accepted_depth3_raises_no_schema_diagnostic`
- `darkmatter-lsp::l1 recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics`

**Required.** One complete L1 run per package on native Windows, on the final
tree, for `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and
`claudine-cli`, using `just cross-check <package> --os windows`. A complete run
that the event-templates fix already made on the same tree counts; do not
repeat it. Load the `os` skill first for how to reach the rig.

**Done when** the implementation log names each of the nine tests as passing,
records the Claudine CLI totals, and states for macOS either a run or the
reason one could not be made from the available hosts.

## 3. A documentation page that links to a feature

`biscuit-terminal/docs/components/index.md` line 3 links to
`renderable/features/2026-06-30-style-everywhere/matrix.md` through
`../../../`. A `docs/` page may not name a feature or fix, and a link may not
climb two or more levels. The log-entries repair recorded "zero current or
retired spec names" in documentation; this page still has one.

**Required.** The page states the layout and style contract in its own words,
or links to a page under `renderable/docs/` that does. If no such page exists,
the matrix content moves into one. The feature directory is not edited.

**Done when** a search of every `docs/` tree for a dated `{date}-{name}`
feature or fix reference finds only generic command examples (such as the
completion example in `claudine/docs/topics/completions/auto-complete.md`).

## 4. Checks of the public contract after the event-templates fix

The event-templates fix promises to preserve the parts of log-entries below
and does not test that it has. Each check is one command and one comparison.
All of them passed on 2026-12-06 against binaries built from the tree holding
that fix's Phases 1 to 5.

Run them again on the final tree. Each one that has no L1 test at the shipped
binary gets one; name the test in the implementation log. A check that fails
is repaired in this spec.

| # | Input | Expected |
| --- | --- | --- |
| 1 | `md compose` of `Hello {{ nmae }}` with `--output json` | exit 0, nothing on stderr, one event `interpolate/undefined-untyped` with `severity: warn`, `type` and `subtype` equal to the code's segments, `trail` and `related` present as lists |
| 2 | the same with `--deny all` | exit 1, nothing on stderr, the same event still `warn` |
| 3 | the same with a `failed` handler printing `{{ err.code }} {{ err.at }}` | the handler's code and `at` equal the report's, character for character |
| 4 | the same with `--deny interpolate/undefined-untyped` | exit 1 |
| 5 | `::file ./child.md mystery=true` | `directive/invalid-option`, `warn`, exit 0; with `--deny directive/invalid-option`, exit 1 |
| 6 | `{{ ping("10.99.1.5") }}` with no grant | `expression/not-allowed`; no packet is sent |
| 7 | `[x](./gone.md)` | `link/missing-file`; with `--allow missing-hyperlinks`, exit 0 |
| 8 | `claudine compose p.md --model one model=two` | exit 2 and one classified entry `command/invalid-value` with a rectangle marker and a template title; no provider starts |
| 9 | `md compose --timestamps` of check 1, without color | the header carries the entry's local time, and the severity appears as text |
| 10 | a search of production source for `user_events::migration::replacement` and `CROSSWALK` | the only readers are the `--allow`/`--deny` selector code in `darkmatter/cli/src/args/policy.rs` and `darkmatter/lib/src/markdown/compose/policy.rs`; nothing classifies an event from the table |

Two further facts were observed while running these and are correct as they
stand. They are recorded so a later reader does not report them:

- A retired selector such as `--deny dm.expression.undeclared_property` is
  refused as an unknown identifier with exit 2. Log-entries retired the old
  selectors at the public switch.
- `md schema validate` reports each problem in its own per-file shape
  (`kind`, `path`, `line`, `column`, `message`) without a classification. It
  is a command result, which log-entries leaves on its existing contract. The
  same violation in `md compose` is `parameters/invalid-type`.

## Closing record for log-entries

When this spec's work is complete:

- if item 2 did not pass, set `os-failing: windows` on this spec and name
  the failing tests;
- note in the implementation log that log-entries finding R1-F10 and its
  five pending child rows (R1-F10.44 to R1-F10.48) are settled by items 1
  and 2.

The log-entries spec, plan, review, and implementation log are not edited.

## Not in this spec

- **Handler, human-in-the-loop, and agent-stream entries.** Log-entries listed
  these as its fourth slice and its plan built slices 0 to 3. Nothing is
  broken; the entries do not exist yet. They need a feature spec of their own
  when the work is wanted, as does the handler design that log-entries refers
  to as `2026-12-01-event-handling`, which has not been written.
- **Anything the event-templates fix owns:** template wording, `detail`
  declarations, excerpts, snapshot restoration, nested editor schemas, the
  error documentation and caller skills, and the real-terminal regressions it
  runs in its last phase.
- **The review/fix sequence in `prompts/fix.yaml`,** which stops after its
  `initialize` step and names task files that do not exist. That is why the
  log-entries cycle did not continue on its own. It is a tooling defect and
  belongs with the prompts.

## Acceptance criteria

1. A full L1 run of `darkmatter` and `claudine` on Linux reports no failure
   and no slow test under the loaded-run rule named in item 1.
2. A complete L1 run of the five packages in item 2 on native Windows
   reports no failure, the nine named tests pass, and every test still at or
   above five seconds is listed with its attempts as item 1 requires.
3. The 41 DMLS tests in item 1 share one prepared Claudine bundle, and none
   lost an assertion.
4. No `docs/` page names a feature or fix.
5. All ten checks in item 4 pass on the final tree, and each binary-level
   check has a named L1 test.
6. `just lint` passes in `darkmatter`, `claudine`, and `biscuit-terminal`.
