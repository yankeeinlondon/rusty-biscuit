---
kind: fix
created: 2026-12-06
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
review-iterations: 0
implemented: true
implemented-by: "claude/opus"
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

# Log entries follow-up

Finish the Windows test verification left by `2026-11-30-log-entries`,
reduce repeated test setup where it costs the most, fix a stale component
documentation link, and verify the public behavior after
`2026-12-05-event-templates-own-their-messages` lands.

The first log-entries review on December 4 reported 12 high and two low
findings. Repairs landed on December 5 in `7c8c77870` and `c4e2c620d`.
The review's repair ledger has 625 rows, of which six remain pending. All
six belong to the Windows timing finding and its five follow-up entries.
The event-templates fix owns the message and detail changes that accounted
for most of the earlier review. This follow-up supplies the missing evidence
for the earlier work without reopening its design or repeating that review.

## Order of work

1. Use the existing Windows timings to choose the fixture repairs in
   section 1. The test repairs and the documentation update can start while
   the event-templates fix is in progress.
2. Once the event-templates fix is in the tree, map the public checks in
   section 4 to existing tests, fill any gaps, and run focused tests while
   making changes.
3. Run the final Linux and native Windows suites for correctness and use
   their timing output for section 1. Reuse qualifying passes for the same
   tree, platform, package, and test selection. After a failed run, resolve
   the failure and rerun the required scope. Avoid repeating a full suite
   solely to collect timing data.

Use the package area's `just test-slice` while iterating locally. On the
Windows rig, use `just cross-check <package> --os windows <test-name fragments>`
for focused runs and confirm the intended tests executed. CI scheduling and
required checks stay under the existing repository rules.

## 1. Slow Level 1 tests on native Windows

Level 1 tests run without a real terminal or external service. For this
follow-up, target the repeated test setup and subprocess work identified in
the existing records.

| Group | Existing evidence | Work |
| --- | --- | --- |
| Darkmatter's Markdown language server (`darkmatter-lsp`) | The log-entries baseline had 152 tests at or above 5 s, up to 7.774 s. The event-templates Phase 4 run had 59, up to 8.49 s. The 35 cases in `claudine_schema_discovery` and six in `claudine_schema_key_parity` identified in Phase 5 repeatedly prepare an installed Claudine bundle. | Share the unchanged bundle's preparation in the test fixtures where it can be reused without changing what the server is being asked to prove. The earlier work used its two attempts on general session startup. Record any remaining startup cost. |
| Claudine CLI | The event-templates Phase 4 run reported 76 tests at 5.0–6.48 s, including 20 in `initialize_state_matrix` and four in `dry_run_body_mode`. Seven of 129 cases in the focused `dry_run_body_mode` run took 5.0–5.68 s. The earlier full run at 100% processor load is historical context. | Count subprocesses in the affected tests and reduce repeated setup or combine calls that answer the same question. Split cases when they exercise independent inputs and still need separate runs. |
| Darkmatter CLI | The earlier depth-four schema batch and child policy-stop occurrence matrix took 5.03 s and 5.07 s at four workers and 4.40 s and 4.58 s alone. Both have since been split. The event-templates Phase 4 run reported four slow tests in `compose_after_initialize` and `supplied_section_recovery`, up to 5.48 s. | Check the already-split replacements in the final Windows suite. Reduce redundant subprocess work in the other affected tests while preserving the tested inputs and outcomes. |

For the language-server tests, keep each test's session, documents, and
writable files private. Share only immutable preparation for the same bundle
contents, format, and resolution inputs. The format with the
`markdown-sequence-states` descriptor needs its own preparation. Tests of
installation, discovery, reload, or edited members must still exercise the
real load from their private fixture. Nextest starts each test in a separate
process, so an in-memory singleton alone cannot share preparation across
cases. If the fixture can safely reuse a prepared result across processes,
invalidate it when its inputs change and publish it atomically so parallel
tests can only read complete results. Keep this change in test infrastructure.
If sharing prepared state would bypass behavior a test is meant to prove,
preserve that path and record the remaining cost under the attempt limit.

Use the repository's [test-speed rules](.claude/skills/rust-testing/test-speed.md).
A test is slow at 5 s or more under ordinary load. On a demonstrably
loaded host, a result from 5 s up to but under 10 s requires a run of that
test alone. At 10 s or more the original result is slow. The Linux Phase 5
record gives isolated examples around 3 s for the language-server fixture
and the two affected Claudine CLI cases. Use the final Linux evidence to
assess any remaining cases instead of opening a Linux performance project
on the strength of those loaded results.

Make at most two repair attempts per shared cause, counting documented
attempts for that same cause. For each new attempt, use existing before
figures where comparable and take a quick, focused sample on the native
Windows rig. Use section 2's final suite for in-package timings. Keep
inputs, assertions, positive controls, deadlines, and test tiers intact.

Record the final cases at or above 5 s with their full package and test
names, host load, available before and after timings, any isolated timings
required by the loaded-host rule, and what each applicable attempt changed.
Mark unavailable or noncomparable timings explicitly. A documented slow
case can remain after the bounded work. An assertion failure, timeout, or
missing required run still needs resolution or an explicit outstanding
entry in the implementation log.

## 2. Complete native Windows results

The log-entries feature carries `os-failing: windows` because its last
timing check stopped after a 7.200 s run of the Claudine CLI test
`launch_refusal_blocks::sequence_tasks::a_provider_tail_mismatch_decided_at_launch_names_the_task`.
It had passed below five seconds in an earlier serial run. The event-templates
Phase 4 Windows run also exposed eight Claudine CLI failures caused by a
line-wrap assertion. The fix passed its 129-case module rerun, leaving a
complete passing Claudine CLI suite to record on the final tree.

From the repository root, use `just cross-check <package> --os windows` for
`darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and
`claudine-cli`. Load the repository's [OS skill](.claude/skills/os/SKILL.md)
for the rig procedure. Reuse any complete qualifying run from the
event-templates fix on the same tree. Record the tested revision, package
totals, and actual passes for the original timing case above and the nine
historical Windows failures below. A filtered run or a test that did not
execute cannot establish a package pass.

- `darkmatter::l1 declined_path_transclusion::fail_fast_surfaces_the_declined_child_link_as_an_error`
- `darkmatter::l1 findings::reported_codes::pending_section_target`
- `darkmatter::l1 findings::reported_codes::remote_needs_approval`
- `darkmatter::l1 findings::reported_codes::transclusion_failure`
- `darkmatter::l1 findings_portable_paths::windows::a_drive_letter_absolute_reference_is_slash_data_and_relative_for_a_person`
- `darkmatter-cli::l1 compose_combined_report::notes_md_json_carries_both_findings_in_one_envelope`
- `darkmatter-cli::l1 schema_validate_baseline_selection::a_broken_baseline_is_one_coded_entry_on_stderr`
- `darkmatter-lsp::l1 claudine_editor_parity::the_cli_accepted_depth3_raises_no_schema_diagnostic`
- `darkmatter-lsp::l1 recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics`

Also record the Windows results and durations for the depth-four sequence
and group cases in the Darkmatter CLI's
[schema bundle tests](darkmatter/cli/tests/l1/claudine_schema_bundle.rs), and
the `human_reports` and `lifecycle_reports` cases for
`recoveries_before_a_childs_own_policy_stop` in its
[occurrence matrix](darkmatter/cli/tests/l1/finding_identity_matrix.rs).

For macOS, reuse qualifying evidence for the final tree if available.
Otherwise verify the changed tests with a focused run on a configured host,
or record the specific tool or host failure that prevented it. The OS skill
documents the previous `just` lookup failure and how to check for it. WSL2
has its own evidence under the normal repository process. Its results do
not establish a native Windows pass.

## 3. Document the component layout and style contract

The introduction in `biscuit-terminal/docs/components/index.md` sends
readers up three directories to a feature's design matrix. It also calls the
terminal trait `Renderable`, although the Biscuit Terminal library exposes
[TerminalRenderable](biscuit-terminal/lib/src/components/renderable.rs), the
trait components use for terminal rendering and fallbacks.

Replace that introduction's feature link with a short explanation of where
layout and style apply. Explain which visual properties Terminal and Browser
honor, how target limitations are documented, and how plain Markdown
preserves structure when it cannot express the styling. Use
[the Renderable layout and style guide](renderable/docs/layout-and-style.md)
to check the wording. Update the trait name and use a repository-root path
for its source link. The component index should be readable on its own.

> **Review note.** A repository-wide search already finds dated feature
> references on other pages. The acceptance check is scoped to the component
> index so this fix can close the broken reference without turning into a
> repository-wide documentation rewrite. Keep the feature matrix as a
> historical record.

## 4. Public behavior after the event-templates fix

The event-templates fix moves message wording into templates. These checks
preserve the surrounding behavior that callers rely on, including exit
status, output streams, and the event a lifecycle handler sees. Use the
December 6 command checks on the tree through Phase 5 as a baseline and
judge the assertions below on the final tree.

Use the shipped command paths with isolated fixtures and the existing Level
1 test helpers. Reuse an existing test when it verifies the expected
outcome, and extend it or add a focused case for any missing assertion.
Record the test names alongside the checks they cover. The source audit in
the last row is a review check. Tests cannot infer an absence of side
effects from a warning string alone. For the ping and provider-refusal
cases, verify dispatch with Darkmatter's
[scripted probe tests](darkmatter/lib/src/markdown/compose/tests/icmp.rs)
and Claudine CLI's
[selection conflict tests](claudine/cli/tests/l1/restored_events.rs), which
check for a fake provider's launch marker.

| Check | Input | Expected |
| --- | --- | --- |
| Default warning | `md compose doc.md --output json` with `Hello {{ nmae }}` and no declaration for `nmae` | Exit 0, empty stderr, one row in `diagnostics` with code `interpolate/undefined-untyped`, severity `warn`, type `interpolate`, subtype `undefined-untyped`, and array-valued `trail` and `related`. |
| Deny all | Same input with `--deny all` | Exit 1, empty stderr, `document: null`, and one row with the same code and `warn` severity. |
| Lifecycle identity | The deny-all case with a `failed` handler that records `{{ err.code }}` and `{{ err.at }}` through `info` | The handler runs once. Its two values in `lifecycle_output` match the diagnostic's `code` and `at` exactly within that invocation. The warning-only run does not enter `failed`. |
| Deny one code | The default warning case with `--deny interpolate/undefined-untyped` | Exit 1 with the selected diagnostic still at `warn`. |
| Unknown inclusion option | `::file ./child.md mystery=true` with a readable `child.md` beside the document | Exit 0, the child text remains in the document, and `directive/invalid-option` is a `warn`. With `--deny directive/invalid-option`, exit 1 and keep the same code and severity. |
| Ping without a grant | `{{ ping("10.99.1.5") }}` with an isolated config that grants no ICMP access | Exit 0 with one `expression/not-allowed` warning whose reason is `icmp_not_granted`. The call resolves to null and the probe backend is never invoked. |
| Missing hyperlink | `[x](./gone.md)` where `gone.md` is absent | Exit 1 with `link/missing-file`. With `--allow missing-hyperlinks`, exit 0 and preserve the link in the composed document. |
| Conflicting model inputs | `claudine compose p.md --model one model=two` with a readable prompt | Exit 2 and one classified stderr entry with the ■ marker, the template title `Invalid Command Argument: --model`, and code `command/invalid-value`. No provider starts. |
| Human timestamp | `md --timestamps compose doc.md --output markdown` with the warning document and color disabled | The warning header spells out `Warning` and shows the local time with its offset. Use the existing deny-all case with a `failed` handler to compare the header against the same event's observation time. The JSON output contract is the same with or without the flag. |
| Migration table use | Audit production references to the migration table and its lookup, including imported names | The lookup supports policy selectors in the `darkmatter-cli` argument parser and the `darkmatter` library's blocking policy. Producers, restorers, and renderers obtain classifications from the captured event or typed facts. |

Keep these two existing command contracts when interpreting the results.

- `--deny dm.expression.undeclared_property` is a retired selector for the
  undefined interpolation event. It is refused as an unknown identifier
  with exit 2. Use the registered `interpolate/undefined-untyped` code.
- `md schema validate doc.md --output json` keeps its per-file validation
  results. For example, a document declaring `count: number(required)`
  under `$schema` and supplying `count: hello` produces a problem with
  `kind`, `path`, `line`, `column`, and `message` in that result.
  Composing that document reports the type error as
  `parameters/invalid-type` in the classified diagnostic envelope.

## Closing record

Record how sections 1 and 2 resolve the original Windows timing finding
(`R1-F10` in the first log-entries review) and its five pending entries.
Mark native Windows evidence as passing, failing, or missing. Use
`os-failing: windows` on this follow-up for a confirmed unresolved Windows
test failure, and name the tests. A blocked run is missing evidence and
does not establish a test failure. Leave the earlier feature's artifacts
as the historical record.

This fix leaves handler, human-in-the-loop, and agent-stream entries for
future feature work. Template wording, detail declarations, excerpts,
snapshot restoration, editor schemas, error documentation, caller skills,
and real-terminal coverage belong to the event-templates fix. The
`prompts/fix.yaml` review workflow is a separate tooling concern.

## Acceptance criteria

1. Final `just test` runs from the Darkmatter and Claudine areas on Linux
   pass. Timing findings follow section 1's loaded-host and attempt rules.
2. All five native Windows L1 suites pass on the final tree. The named
   cases in section 2 have explicit pass evidence and the timing record
   accounts for the split tests and any remaining slow cases. The log
   records macOS evidence or the specific blocker.
3. The language-server fixture shares preparation where that preserves the
   behavior under test. Private sessions and all assertions are preserved.
   The implementation log records any remaining setup cost and the
   applicable attempts or prior evidence described in section 1.
4. The component index explains the contract and points readers to the
   terminal trait's source using the path convention in section 3.
5. Section 4's public behavior holds on the final tree, with named Level 1
   coverage for each command check and a recorded migration-table audit.
6. `just lint` passes in the Darkmatter and Claudine areas. The
   documentation-only update is verified by checking the rendered links
   and wording.

## Open Questions

None.