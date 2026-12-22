---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Collection selection reads pending command text during reference checks
      result: fixed
    - id: R1-F2
      priority: high
      description: Unquoted mixed targets bypass their guards
      result: fixed
    - id: R1-F3
      priority: high
      description: Unreached targets still deliver call advisories and fail denial policies
      result: fixed
    - id: R1-F4
      priority: medium
      description: Constant-condition classification loses authored quoting and call syntax
      result: fixed
    - id: R1-F5
      priority: medium
      description: Approval discovery suppresses target failures beyond the allowed lookup miss
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-12T17:34:31-08:00
spec: 2026-12-04-guarded-inclusion-targets/spec.md
next: 2026-12-04-guarded-inclusion-targets/review-2.md
implemented: true
description: A **fix** review of `2026-12-04-guarded-inclusion-targets/spec.md`
fix: 2026-12-04-guarded-inclusion-targets/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-12T17:48:11-08:00"
---

# Review 1: Guarded inclusion targets

The fix is **not production ready**. The common optional-file cases work, and
the approval boundary for available local and permitted remote children is
preserved. Five remaining defects affect guard handling, warning delivery,
or the discovery exception. All have a repair within the specification;
none requires an author ruling.

## Findings

### R1-F1 — Collection selection reads pending command text during reference checks

**Priority: high. Authority: spec.** “A collection's explicit selection
conditions (a `::filter` predicate or `filter=`, `while=`, or `until=`) can also
omit a copy before its inclusions are reached.” The spec also preserves the
existing defer-or-report behavior when reference inspection cannot yet know
a condition. The reference check before `md compose` instead reports a missing
inclusion that actual composition omits.

Defect class: an execution-dependent selection is classified using the
unevaluated command string as though it were the command's result.

In Darkmatter, [the pending-guard detector](darkmatter/lib/src/markdown/reference/graph.rs:814)
checks an inclusion's own and enclosing `when=` values, but never the
selection predicates. This incomplete decision allows the reference walker
to validate a copy that the run will exclude.

Reproduction: write `flag.toml` as `[flags]` followed by `value = off`, allow
`prefix git config` in the fixture user's `permissions.shell-commands`, and
compose this document from that fixture directory:

```md
---
flag: $(git config --file flag.toml flags.value)
names: [a]
$schema:
  flag: string
  names: string[](required)
---
Intro

::filter names "n => flag != 'off'"
::file ./absent.md
::end-filter

Outro
```

The current `md compose --output json` exits 1 with
`transclude/missing-file` at the inclusion. The public Darkmatter
`Markdown::compose_with` API returns `Intro` and `Outro`, without warnings.
The public reference validator with `ComposeOptions::for_reference_check`
reports one issue. The command text is unequal to `off`; its actual output
is `off`. This is a disagreement between the advisory check and execution,
not an approval refusal.

The sweep used the same fixture with one selection changed per case, for
both local-file consumers:

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F1.1 | `::filter` predicate → `::file` | `n => flag != 'off'` | One reference issue; CLI refuses; direct composition succeeds | Defer the reference decision; composition omits the copy |
| R1-F1.2 | `::filter` predicate → `::code` | Same predicate | Same failure | Same deferral |
| R1-F1.3 | `::map filter=` → `::file` | Same predicate | Same failure | Same deferral |
| R1-F1.4 | `::map filter=` → `::code` | Same predicate | Same failure | Same deferral |
| R1-F1.5 | `::map while=` → `::file` | Same predicate | Same failure | Same deferral |
| R1-F1.6 | `::map while=` → `::code` | Same predicate | Same failure | Same deferral |
| R1-F1.7 | `::map until=` → `::file` | `n => flag == 'off'` | Same failure | Same deferral |
| R1-F1.8 | `::map until=` → `::code` | Same predicate | Same failure | Same deferral |
| R1-F1.9 | Inclusion's own `when=` | `flag != 'off'`, each local-file consumer | Zero reference issues; composition succeeds | Clean |
| R1-F1.10 | Enclosing block `when=` | Same condition, each local-file consumer | Zero issues; composition succeeds | Clean |
| R1-F1.11 | Map and filter region `when=` | Same condition, each local-file consumer | Zero issues; composition succeeds | Clean |

Both consumers use the same pending-guard detector. `::url` also passes
through it; its target validation is URL validation rather than the local
existence check that exposes these failures. The repair must make the
pending-selection decision before dispatching any of the three consumers.

**Recommended repair:** retain the authored selection expressions and test
their dependencies alongside `when=` dependencies. Leave affected copies
to composition without weakening condition-blind approval discovery. Add
public reference-result tests for the four selection forms and one CLI
wiring case, retaining the successful direct-composition control.

### R1-F2 — Unquoted mixed targets bypass their guards

**Priority: high. Authority: spec.** “A false result removes the inclusion
… before either reader evaluates the target expression” and “The inclusion
emits no target warning, including under `--deny`.” There is no exception
for an unquoted path template starting with interpolation.

Defect class: an incomplete target-token boundary causes the target to be
evaluated before its guard, and can reinterpret part of a path as syntax.

Darkmatter's [late-target classifier](darkmatter/lib/src/markdown/compose/directive_targets.rs:647)
deliberately declines `{{ expression }}/suffix` because the scanner ends its
token at the closing braces. The early whole-value pass then evaluates
that prefix as an independent target.

A small realistic case is `dir: null` with
`::file {{ dir }}/notes.md when="dir"`: the CLI succeeds but emits
`transclude/missing`, even though the guard is false. Adding `--deny all`
makes the otherwise inactive inclusion block composition. An observable
failure uses:

```md
Intro

::file {{ load_data('missing.json').path }}/notes.md when="false"

Outro
```

The CLI exits 1 with `transclude/missing-file` for `missing.json` instead of
skipping the target and reporting only the constant-condition warning.
Quoting the whole target makes this case behave correctly.

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F2.1 | `::file` own guard | Unquoted mixed target; missing target-data file | Target expression fails | Skip expression |
| R1-F2.2 | `::code` own guard | Same | Same failure | Skip expression |
| R1-F2.3 | `::url` own guard | Same | Same failure | Skip expression |
| R1-F2.4 | False enclosing block | Same target, each of the three directives | All fail on target evaluation | Skip expressions |
| R1-F2.5 | False map `when=` | Same target, each directive, two candidate items | All fail on target evaluation | Skip expressions |
| R1-F2.6 | Filter predicate excluding every item | Same target, each directive | All fail on target evaluation | Skip expressions; no constant-`when=` warning |
| R1-F2.7 | Quoted mixed targets | The preceding twelve directive/guard combinations | All compose, with only applicable condition warnings | Clean |
| R1-F2.8 | Whole-expression targets | Quoted and unquoted null/empty values under inactive guards | Existing public tests pass for all three directives | Clean |
| R1-F2.9 | Early concrete rewrite | `dir: "my notes"`; unquoted `{{ dir }}/log.md`, existing child; `::file` and `::code` | Malformed directive without guard; wrong missing filename with true guard | One concrete target, preserving suffix and spaces |

The scanner result feeds the early rewriter, the late-target reservation,
approval preparation, and reference preparation; a fix only in the runtime
inclusion walker would leave the other paths evaluating the prefix early.

**Recommended repair:** make the authored target scanner retain the suffix
of an interpolation-led unquoted template, then evaluate and encode the
complete target as one value at the appropriate existing stage. Preserve
unguarded interpolation timing. This repairs an existing target spelling;
it does not need a new syntax or a general escaping framework.

### R1-F3 — Unreached targets still deliver call advisories and fail denial policies

**Priority: high. Authority: spec.** “The inclusion emits no target warning,
including under `--deny`; a diagnostic from the condition itself still
applies.” The plan also explicitly retains target-call advisories by
authored span for delivery when reached. The implementation log records
that delayed delivery was not completed.

Defect class: a passive advisory is published before the runtime decision
that determines whether its target is reached.

Darkmatter's [call-precheck integration](darkmatter/lib/src/markdown/compose/pipeline/mod.rs:1191)
immediately adds every call advisory to the report; the precheck can also
block on those warnings. Reserving the target from interpolation therefore
does not reserve its diagnostics.

For example, a report filename can use a year supplied as text:

```md
---
year: "2026"
enabled: false
$schema:
  year: string
  enabled: boolean
---
Intro

::file "./reports/{{ min(year, 2025) }}.md" when="enabled"

Outro
```

`md compose --deny all --output json` exits 1 with a warning classified
`expression/arguments/invalid-type`. Without denial it still publishes
that target advisory. The nonconstant false guard should omit the target
silently. As a control, setting `enabled: true` and creating
`reports/2025.md` successfully includes it and reports the numeric-conversion
advisory, proving that this is a permitted call rather than an authored
syntax/type error that must always be rejected.

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F3.1 | `::file` own guard | False property guard, numeric conversion inside target template | Warning blocks `--deny all` | No target advisory |
| R1-F3.2 | `::code` own guard | Same | Same | No target advisory |
| R1-F3.3 | `::url` own guard | Same conversion in target template | Same | No target advisory |
| R1-F3.4 | Enclosing block `when=` | Same template under false property guard | Same | No target advisory |
| R1-F3.5 | Map `when=` | Same template, two candidate items | Same | No target advisory |
| R1-F3.6 | Filter `when=` | Same template, two candidate items | Same | No target advisory |
| R1-F3.7 | Active file/code/block/map/filter controls | Same fixtures with true guard and existing report | Inclusion succeeds with advisory | Clean active behavior; preserve it |
| R1-F3.8 | Whole-expression call advisory | `file_exists('https://')` in whole quoted target, false guard | Publishes `expression/arguments/invalid-value` | Reserve advisory until target is reached |

The shared precheck is the source for all these sites; its warning result
also feeds the blocking policy before target evaluation. Runtime target
evaluation alone cannot remove a warning that already stopped the run.

**Recommended repair:** keep passive checking of authored syntax and
definitely invalid calls, but hold guarded-target advisories with their
authored sites. Deliver them only on a reached target, once per appropriate
occurrence, before its effects. Test inactive targets with `--deny all` and
active targets with the same advisory and location.

### R1-F4 — Constant-condition classification loses authored quoting and call syntax

**Priority: medium. Authority: spec.** “Use the parsed authored expression”
and “a function call anywhere in the expression … does not qualify.” The
warning is required for a reached constant-false guard and must support
exact-code denial.

Defect class: normalization erases distinctions that the authored-syntax
classification needs, causing both false negatives and false positives.

In Darkmatter, [the authored-text equality check](darkmatter/lib/src/markdown/compose/conditions.rs:240)
rejects a condition whose quoted value decoded escapes. Separately,
[the constant classifier](darkmatter/lib/src/markdown/compose/conditions.rs:269)
accepts every two-argument `and` call because `&&` lowers to that same AST
shape.

```md
::file ./absent.md when="\"a\" == \"b\""
::file ./absent.md when="and(false, true)"
```

The first line is a constant string comparison, but produces no warning.
The second contains an authored function call, but produces
`condition/always-false`. With exact-code denial the first exits 0 and the
second exits 1, reversing the required outcomes. Neither requires file
access during composition.

For the following rows, the three shapes were ordinary `false` (positive
control), the escaped comparison above, and explicit `and(false, true)`.
Every owner was tested independently through the current CLI:

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | `::file when=` | All three shapes | Warn / silent / warn | Warn / warn / silent |
| R1-F4.2 | `::code when=` | All three | Same | Same expected sequence |
| R1-F4.3 | `::url when=` | All three, syntactically valid URL | Same | Same expected sequence |
| R1-F4.4 | `::block when=` containing inclusion | All three | Same | Same expected sequence |
| R1-F4.5 | `::map when=` containing inclusion | All three, declared collection | Same | Same expected sequence |
| R1-F4.6 | `::filter when=` containing inclusion | All three, declared collection | Same | Same expected sequence |
| R1-F4.7 | Exact `--deny condition/always-false` | The eighteen owner/shape combinations | Exit 1 / 0 / 1 | Exit 1 / 1 / 0 |
| R1-F4.8 | Claudine dry-run warning projection | File owner, same three shapes | Warn / silent / warn | Warn / warn / silent |
| R1-F4.9 | `&&`, reads, interpolation, repeated/pruned guards | Existing public tests | Expected warning decisions/counts pass | Clean controls; retain them |

**Recommended repair:** classify decoded authored expressions while keeping
their quoted-value offset map for location, and retain the distinction
between authored `&&` and an explicit call. Do not solve the latter by
suppressing all conjunction warnings. Extend the existing owner tests with
these two spellings and verify exact-code denial and preview parity.

### R1-F5 — Approval discovery suppresses target failures beyond the allowed lookup miss

**Priority: medium. Authority: spec.** Discovery excuses targets yielding
no value or a typed local no-match. “Other resolution failures … and errors
that make discovery unable to establish a target or command shape retain
their current handling.” A malformed existing data file used to compute a
target is neither absence nor a local lookup miss.

Defect class: a recovery selected by source-span overlap swallows every
evaluation failure instead of examining its typed cause.

Darkmatter retries both [whole-target rewriting](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:604)
and [template rewriting](darkmatter/lib/src/markdown/compose/inline/interpolation.rs:294)
after excluding any failed guarded-target span. The collector's
`guarded_miss` then also accepts a remaining interpolation spelling without
requiring `ResolutionFailure::NoMatch`.

Write an existing `bad.json` containing `{ bad json`, then use:

```md
Intro

::file "{{ load_data('bad.json').path }}" when="false"

Outro
```

The public `Markdown::compose_preflight` API returns success with zero
commands. `md compose` succeeds with only the constant-condition warning.
Discovery has silently abandoned a target it could not establish because
an existing input failed parsing. A true guard would discover the failure
later, after the up-front check that was supposed to retain it.

The public-API sweep used whole targets and mixed templates, under an own
false guard, false block, false map gate, and excluding filter predicate:

| Instance | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R1-F5.1 | Whole-target evaluator → file discovery | Malformed existing JSON, four guard forms | All preflights succeed, zero commands | Located data parse failure |
| R1-F5.2 | Whole-target evaluator → code discovery | Same | Same | Same failure |
| R1-F5.3 | Whole-target evaluator → URL discovery | Same | Same | Same failure before URL resolution |
| R1-F5.4 | Template body evaluator → file discovery | `"./{{ load_data('bad.json').path }}"`, four guards | All succeed | Same failure |
| R1-F5.5 | Template body evaluator → code discovery | Same | Same | Same failure |
| R1-F5.6 | Template body evaluator → URL discovery | Same | Same | Same failure before URL resolution |
| R1-F5.7 | Code and Markdown collector resolution branches | Unevaluated interpolation left by those retries | Both accept unresolved spelling as guarded miss | Do not turn a non-missing evaluation failure into a lookup exception |
| R1-F5.8 | Available child processing | Concrete false-guarded child containing `::file ""` | Preflight returns `directive/malformed` | Clean: preserve child failure |
| R1-F5.9 | Other reference failure | False-guarded literal `https://` file target | Preflight returns `transclude/malformed-path` | Clean: preserve non-missing resolution failure |
| R1-F5.10 | Allowed absence and available-child controls | Guarded absent local target; existing ordinary child | Preflight succeeds | Clean; existing child-command approval tests also pass |

**Recommended repair:** use the target failure's typed cause to preserve
non-missing errors while continuing for the specified absent/no-match
cases and existing pending-value handling. Remove the blanket
“contains interpolation” escape once the original failure is retained.
This needs bounded error classification at the existing retry boundary,
not a new file-format validation layer.

## Implementation decisions (informational)

Two independent sub-agents read the specification and implementation log in
parallel before the code comparison. The log has 25 frontmatter decision
entries and no separate “Decided during implementation” heading or separate
implementation record. The specification contains no blanket implementer
autonomy clause. Its remote-child rule is already an author decision.

Every listed choice was assessed against the stopping rules. Accepted
choices below are recommended as implemented; incomplete choices have
ordinary findings with a recommended repair. None warrants interrupting
the author or adding a later human-review item.

| Log decision | Review assessment |
|---|---|
| Keep unguarded path templates in ordinary body interpolation | Accept existing timing; repair the interpolation-led token boundary in R1-F2 without moving unguarded evaluation. |
| Encode safe concrete values without quotes; quote other values | Accept. Round-trip preservation matters; unconditional quoting is an internal plan detail. |
| Mark deferred target bytes as data | Accept. Prevents a second body interpolation while retaining authored preview bytes. |
| Store the lazy inclusion index in `AuthoredBody` | Accept internal ownership and operation-specific queries. |
| Delay only targets ending at a token boundary | Incomplete: R1-F2. |
| Initially keep reference targets eager until Phase 3 | Superseded by Phase 3's late reference evaluation; not outstanding work. |
| Retry past failed guarded target expressions during discovery | Too broad: R1-F5. Retain the specified typed exceptions. |
| Keep target-call advisories upfront | Incomplete: R1-F3. |
| Do not count an absent late target as an applied interpolation | Accept unspecified internal accounting. |
| Preserve an undecidable dry-run block and its inclusions | Required by the spec; accept the preview change. |
| Keep an interpolation deferral beside the reached target's transclusion deferral | Accept. There is one transclusion deferral; the separate expression record preserves its reason. |
| Deduplicate a stop without an inclusion trail against a matching reference finding | Accept the bounded cause/document/slot comparison; no new public format is needed. |
| Replace obsolete combined-report fixtures with a child that actually fails discovery | Accept; retain the direct false-block success control. |
| Share remote fetch runtimes; record unread remote targets for repeated copies; compare runtime settings; use captured network grants | Accept. Focused loopback and runtime-sharing tests pass. Inspecting permitted remote children below false guards follows the existing author ruling. |
| Treat two-argument `and` as an operator | Preserve `&&` support, but distinguish explicit calls: R1-F4. |
| Register the active warning code without inventing a legacy code | Accept; exact-code denial and language-server tests pass. |
| Allow optional `certain` beside required typed `directive` | Accept the common event-placement field. |
| Require byte equality between authored and evaluated conditions | Incomplete for escaped quoted values: R1-F4. |
| Check policy stops after every false gate | Accept; a condition's blocking diagnostic stops at its own gate. |
| Special-case pending command outputs in guards but omit selection predicates | Incomplete: R1-F1. |
| Use a throwaway report for reference-target evaluation | Accept composition as the nullable-warning delivery surface. |
| Make Claudine dry-run references follow guards | Required by the spec; accept. |
| Defer a missing target behind a launch-time group guard | Required by the spec; accept. |
| Leave the editor's own-guard nullable hint unchanged and document it | Accept the passive editor limit; changing nullable hints is unnecessary for the required event-code/detail support. |
| Replace the cross-platform null-directory test with an implicit relative template miss | Accept. The spec retains non-missing path failures; the original Windows-shaped result is not a guard regression. |

Additional choices or deferred work recorded in phase prose:

- Public L1 boundary tests replace planned private transclusion tests; this
  is appropriate evidence for discovery and composition together.
- `WrittenExpansion`, `BodyRewrite`, and `ScanMode: Copy` are internal
  implementation choices with no author decision needed.
- No throughput threshold calls for a benchmark; the observable work and
  correctness assertions are the useful checks here.
- Source ordering of warning delivery and existing graph JSON line numbering
  were left unchanged. The spec requires warning identity, count, and
  authored event location, not a new delivery order or graph format.
- The log records an unresolved installed caller-skill documentation link
  caused by the existing publisher. No publisher behavior was changed by
  this fix; it does not prevent using the newly published guarded examples.
- Intermediate reference work and cross-OS checks were deferred to later
  phases and then completed. Windows/WSL speed work remains unattempted and
  is reported below, as required; it does not block this Linux review.

No implementation-log statement was verified false and in need of an
in-place correction. In particular, historical phase notes were not treated
as claims about the final implementation, and “one transclusion deferral”
does not claim the absence of a separate interpolation deferral.

## Verification and coverage

This review ran the current tree's canonical `just test-slice` recipes on
Linux. All **50 selected tests passed**, with no test at or above five
seconds:

| Surface | Verification level and evidence | Result |
|---|---|---|
| Shared compose table, quoting, true-guard recovery, collections, authored locations, dry-run deferrals, reference consumers | L1, 30 tests across `guarded_inclusion`, `directive_targets_compose`, and `reference_inclusion_targets::guarded_targets` | Pass; the newly reproduced gaps above are absent from those cases |
| Remote child discovery, denied/pending hosts, failed fetches, request sharing, inactive URL expressions, late-child approval and empty approval graph | L1, 10 public integration tests | Pass |
| JSON event location/detail, exact denial, failed handler, repeated/pruned warning counts | L1, 2 CLI process tests | Pass |
| Lifecycle code/detail completion, validation, required enum in both hosts | L1, 3 language-server tests | Pass |
| Library, `md`, Claudine compose and dry-run entry-point parity | L1, 5 Claudine CLI tests | Pass |

The three slice filters were:

```text
darkmatter: test(/^guarded_inclusion::/) | test(/^directive_targets_compose::/) | test(/^reference_inclusion_targets::guarded_targets::/)
darkmatter: test(/^network_approval::network_approval_/) | test(/^collection_discovery::late_repeated_target::/) | test(/^user_event_occurrences::constant_false/) | test(/^registered_error_codes::constant_false/)
claudine: test(/^entry_point_parity::guarded_inclusion/)
```

Additional one-shot probes used the freshly built `target/debug/md`,
`target/debug/claudine`, and the built Darkmatter library through public
composition, approval, and reference APIs. They used fixture-owned files,
home/configuration, and working directories, with no provider launches or
interactive approval. Each finding lists its reproductions and controls.

L1 is the appropriate level for these file, expression, diagnostic, and
language-server contracts. The spec adds no terminal-keyboard or emulator
rendering requirement that needs L2 or L3. New modules are declared by the
consolidated L1 targets, and the slices demonstrate that the relevant tests
are compiled and selected. Cross-OS evidence remains a CI concern, not a
readiness condition of this review.

`just check-tier-coverage darkmatter` and
`just check-tier-coverage claudine` both passed with zero stranded tests.

The input robustness matrix is not applicable: the changed readers handle
Markdown directive/expression grammar rather than a newly added or changed
configuration/file-format loader. R1-F5 concerns preserving an existing
loader's typed failure across target evaluation, not changing that loader.

The required overview, directive, expression, approval, map/filter, event,
README, repo-skill, caller-skill, and live-prompt updates are present. The
implementation log records both required live review-prompt previews and
caller-skill publication. Those internal prompts remain outside ordinary
test inputs.

### Reported slow tests

The review's Linux slices had none: the longest Darkmatter selected test
was about 1.01 seconds and the longest Claudine selected test about 1.45
seconds. No speed repair was needed in this review.

The implementation's Phase 5 record reports these other-host measurements;
they are informational under the readiness rules:

- Windows/WSL `entry_point_parity::guarded_inclusion_*`: about 6.2 seconds;
  individual names, isolated times, and before/after figures were not recorded.
- WSL `validate_refs::compose_and_reference_commands_report_inclusion_failures_alike`:
  5.6 seconds; no isolated or after figure recorded.
- WSL `dry_run_group_scope::*`: 5–12 seconds; individual names and isolated
  or after figures were not recorded.
- WSL language-server modules `claudine_editor_parity`, `affected_refresh`,
  `claudine_task_guards`, and `claudine_schema_discovery`: 16 tests at or
  above five seconds in a 119-test slice, up to 16 seconds. Individual
  names and before/after figures were not recorded.
- macOS: one unnamed Claudine CLI test out of 9,306; duration unrecorded.
  Windows Claudine CLI: 506, then 157 slow tests out of 7,905; WSL Claudine
  CLI: 1,254 out of 9,307; Windows Darkmatter: one, then 32 out of 14,609.
  The record supplies counts rather than a per-test inventory.

No speed attempts were recorded for those other-host groups. Missing names
or measurements are stated here rather than turned into review findings or
invented as new evidence. This review does not claim those other-host runs
were free of slow tests.

This is the first implementation review; there are no previous findings to
close or carry forward.

## Repair

> **started at:** 2026-12-12T17:48:11-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Collection selection reads pending command text during reference checks. Class: the reference check decides whether pending command output affects an inclusion by looking only at `when=` conditions, so collection selection predicates are evaluated against the unexecuted command text as if it were the command's result. Sweep: `grep -rn reads_pending_guard` → 2 (one detector, one caller); `grep -rn for_reference_check` → 3 callers (md CLI, Claudine prepare, docs) | fixed | All children fixed or clean, including late row R1-F1.18. The guard-region index keeps selection callback spans; `reads_pending_guard` (`reference/graph.rs`) tests them with decoded text alongside `when=`, before `::file`/`::code`/`::url` dispatch. Approval discovery is unchanged (still condition-blind). |
| R1-F1.1 | `::filter` predicate → `::file`: defer reference decision; composition omits copy | fixed | `reference_inclusion_targets::guarded_targets::pending_selections` row for `::filter` predicate → `::file`: failed before (recorded `./absent.md`, one issue); now zero records/issues under `for_reference_check`; approval walk + `compose_with` control returns `Intro Outro`, no warnings |
| R1-F1.2 | `::filter` predicate → `::code`: defer | fixed | Same module, `::filter` → `::code` row; failed before, passes now |
| R1-F1.3 | `::map filter=` → `::file`: defer | fixed | Same module, `::map filter=` → `::file` row |
| R1-F1.4 | `::map filter=` → `::code`: defer | fixed | Same module, `::map filter=` → `::code` row |
| R1-F1.5 | `::map while=` → `::file`: defer | fixed | Same module, `::map while=` → `::file` row |
| R1-F1.6 | `::map while=` → `::code`: defer | fixed | Same module, `::map while=` → `::code` row |
| R1-F1.7 | `::map until=` → `::file`: defer | fixed | Same module, `::map until=` → `::file` row (`flag == 'off'`) |
| R1-F1.8 | `::map until=` → `::code`: defer | fixed | Same module, `::map until=` → `::code` row |
| R1-F1.9 | Inclusion's own `when=` reading pending value: clean control | clean | Own-`when=` control rows (`::file`, `::code`) pass before and after: zero issues |
| R1-F1.10 | Enclosing block `when=`: clean control | clean | Enclosing `::block when=` control rows pass before and after |
| R1-F1.11 | Map and filter region `when=`: clean control | clean | `::map`/`::filter` region `when=` control rows pass before and after |
| R1-F1.12 | Guard-region index keeps selections only as a `selects` flag, so the detector cannot test selection dependencies (root data gap): retain selection expression spans | fixed | `GuardRegion` keeps each selecting callback's span; unit tests `directive_targets::tests::index_keeps_each_selecting_callback_as_authored` and `index_guard_spans_decode_to_the_evaluated_expressions`; `candidate.rs` `reads_pending_callback` ignores the callback's own parameters (unit test) |
| R1-F1.13 | `::url` consumer passes the same detector: deferred alike | fixed | `a_pending_selection_defers_a_url`: before, the URL was recorded; now no record/issue and the loopback server receives 0 requests |
| R1-F1.14 | Selection evaluating false on command text during reference prep drops the copy: must leave the decision to composition, not report | clean | `a_selection_false_on_the_command_text_leaves_the_miss_to_composition`: the reference check drops the copy (silent) and composition, after running the command, keeps the copy and reports `transclude/missing-file` itself. This is the spec's existing defer behavior, matching a pending `::block when=`; no extra result is lost because composition reports the reached miss |
| R1-F1.15 | Collection source key that is itself a pending output: copy count depends on command text during reference check | fixed | `a_pending_source_leaves_its_copies_to_composition`: before, the reference check failed with `Collection(InvalidSource)` evaluating the command text as the source; now `collection_blocks/engine.rs` leaves a collection whose source reads a pending output as written (reference check only; dry run and approval unchanged) and `md compose` reports composition's own verdict |
| R1-F1.16 | Claudine consumers (`unresolved_inclusions`, dry-run preview) inherit the reference validator: same deferral | clean | `dry_run_independent_references::an_inclusion_behind_a_selection_reading_a_command_value_is_not_reported` (`::filter` predicate, `until=`, own `when=`): exit 0, only not-checked rows, no `transclude/missing-file`. Claudine's dry run already deferred the whole collection; the test pins it. Not run against pre-fix code |
| R1-F1.17 | `md compose` CLI reference check wiring: exits 0 for the review reproduction | fixed | `compose_transclusion::compose_leaves_a_pending_selection_to_composition`: `md compose` on the review reproduction exits 0 with `Intro Outro` and no `transclude/` diagnostic |
| R1-F1.18 | Found late: a guard value with an escaped quote (own `when=`, region `when=`, selection callback) was parsed from raw authored text by the pending-guard detector, so it never parsed and the check evaluated it against command text | fixed | `reads_pending_guard` decodes each guard with `conditions::decoded_value` (now `pub(crate)`); 4 `pending_selections::an_escaped_*` rows (own `when=`, `::block when=`, `::filter` predicate, `::map until=`) fail without the fix and pass with it; other span readers (`constant_guard`, `is_guarded`, `inclusion_reach`, hold logic, collect.rs) checked: none parse raw guard text |
| R1-F2 | Unquoted mixed targets bypass their guards. Class: when an unquoted directive argument starts with an interpolation, the shared value tokenizer reads it as a bracket-balanced value and stops at the closing braces, so the prefix is evaluated as a standalone target and the remainder becomes directive syntax. Sweep: `grep -rn "\.read_value(" darkmatter/lib/src` → 15 (13 non-test); `scan_darkmatter_directives*` → 11 non-test target consumers | fixed | All children fixed or clean, including late row R1-F2.18. `Cursor::read_value`/`read_bare_value` (`parse_utils.rs`) read an unquoted value as one token through every balanced `{{ … }}` segment (spaces allowed inside), wherever it sits; a single-`{` JSON value still stops at its closer. `rewrite_directive_targets` renders an unguarded unquoted template as one encoded token at its existing stage; guarded tokens become late targets |
| R1-F2.1 | `::file` own guard, unquoted mixed target with missing data file: skip expression | fixed | `guarded_inclusion::guarded_inclusion_unquoted_mixed_file_own_guard` (approval walk then composition): only `condition/always-false`. `dir: null` case: `guarded_inclusion_an_unquoted_mixed_target_with_a_null_root_is_silent_under_its_guard` under deny-all; CLI `compose_transclusion::compose_unquoted_mixed_target_under_a_false_guard_passes_deny_all` exits 0 |
| R1-F2.2 | `::code` own guard: skip expression | fixed | `guarded_inclusion_unquoted_mixed_code_own_guard` |
| R1-F2.3 | `::url` own guard: skip expression | fixed | `guarded_inclusion_unquoted_mixed_url_own_guard` |
| R1-F2.4 | False enclosing block, each directive: skip expressions | fixed | `guarded_inclusion_unquoted_mixed_{file,code,url}_false_block` |
| R1-F2.5 | False map `when=`, each directive, two items: skip expressions | fixed | `guarded_inclusion_unquoted_mixed_{file,code,url}_false_map` (two items) |
| R1-F2.6 | Filter predicate excluding every item, each directive: skip; no constant-`when=` warning | fixed | `guarded_inclusion_unquoted_mixed_{file,code,url}_excluding_filter`: no warnings at all |
| R1-F2.7 | Quoted mixed targets, twelve combinations: clean control | clean | `guarded_inclusion_quoted_mixed_*` (12 rows from the same macro) pass |
| R1-F2.8 | Whole-expression targets, quoted and unquoted null/empty, inactive guards: clean control | clean | Existing guarded/unguarded null and empty tests and all of `directive_targets_compose::` pass |
| R1-F2.9 | Early concrete rewrite: `dir: "my notes"`, unquoted `{{ dir }}/log.md`, `::file` and `::code`: one concrete target preserving suffix and spaces | fixed | `guarded_inclusion_an_unquoted_mixed_target_renders_one_target_with_spaces` (`::file`, `::code`; no guard, `when="true"`, `when="dir"`) includes `my notes/log.md`; `guarded_inclusion_an_unquoted_template_of_several_interpolations_is_one_target` covers `{{ dir }}/{{ name }}.md` and `{{ dir }}{{ rest }}.md`. Before: `directive/malformed` / wrong missing filename |
| R1-F2.10 | Scanner root (`Cursor::read_value` balanced-value branch) and lenient `read_target`/`read_options` | fixed | Unit tests `parse_utils::tests::interpolation_led_value_keeps_its_suffix`, `bare_value_runs_through_mid_token_interpolations`, `bare_value_reads_an_unterminated_mid_token_brace_as_text`, `single_brace_json_value_stops_at_its_closer`. Decision: an unterminated leading `{{` still errors; a later one is plain text to whitespace, as bare values were read before |
| R1-F2.11 | Strict transclusion parser (same scanner) reads suffix as an option | fixed | Strict transclusion parser uses the same `read_value`; exercised by the R1-F2.9 tests; `compose::transclusion::` unit tests pass (71) |
| R1-F2.12 | Late-target classifier and authored inclusion-site spans record only the prefix | fixed | `directive_targets::tests::index_records_the_target_token_and_own_when_value` rows show the inclusion-site span covering the whole token (led and mid-token) |
| R1-F2.13 | Public nullability analysis (`analyze_directive_targets`) reports the prefix as a whole-value target | fixed | `directive_target_analysis::integrates_whole_targets_with_direct_and_nested_guard_narrowing` includes `::file {{ log }}/unquoted.md` and still finds 6 whole-value targets (mixed token is a template) |
| R1-F2.14 | Approval discovery target spans (guarded miss, dynamic-target detection, pending shell input spans) | fixed | The macro rows run the approval walk before composition; discovery takes the whole token from the same scanner |
| R1-F2.15 | Reference preparation (strict parse, pending body targets, reach) | fixed | `reference_inclusion_targets::guarded_targets::an_unquoted_mixed_target_is_one_guarded_reference` (led and mid-token): no record or issue under a false guard; `my notes/log.md` recorded when active |
| R1-F2.16 | DMLS directive overlay and graph substrate spans share the scanner | clean | DMLS inherits the scanner; `overlay::(directives\|collections\|shell)::`, `graph::substrate::`, `providers::(dsl\|semantic_tokens)::` (116) plus `expression_scopes`, `referenced_targets`, `user_event_templates` (75) and `lsp_session` (112) pass |
| R1-F2.17 | Other `read_value` users: option values (`set=` JSON objects), `::toc-linking`/`::file-links` targets, page/collection/shell block parsers | clean | Single-`{` JSON option values unchanged (unit test); `x={{ a }}b` is now one option value instead of a value plus a stray key. Page/collection/shell block parsers (165) and toc-linking/file-links/directives_api (147) unit tests pass |
| R1-F2.18 | Found late: an unquoted target with an interpolation in the middle (`./x-{{ load_data('missing.json').path }}.md when="false"`) was split at the first space inside the braces, so the expression ran before its guard (`md compose` exited 1 with `transclude/missing-file`) | fixed | `read_bare_value` now reads balanced `{{ … }}` segments and replaces `read_interpolation_led_value`; `mid_target_rows!` (24 rows: file/code/url × own/block/map/filter, plus quoted controls), null-root deny-all and spaces cases, reference rows, and `held_advisory_unquoted_mid_*`; 6 rows failed before, all pass after; built `md compose` on the reproduction exits 0 with only `condition/always-false` |
| R1-F3 | Unreached targets still deliver call advisories and fail denial policies. Class: a passive advisory is published, and can trip the blocking policy, before the runtime decision that determines whether its site is reached. Sweep: `grep -rn "run_call_precheck\|call_precheck::"` → 7 hits, one integration; `check_document(` → 1 caller | fixed | All children fixed or clean. After the passive call check, `hold_guarded_target_advisories` (`call_precheck.rs`) holds warnings whose span lies in a guarded target token (via `inclusion_reach`), keyed by the token's authored start (`LateTarget::authored`), out of the upfront report and upfront `policy.blocking`. `ComposeReport::deliver_held_advisories` releases them in the engine's `InclusionReach::Late` branch before its `watch.check`, once per site. Definite call errors, condition diagnostics, and non-target `{{ }}` stay upfront. Residual risk recorded: a later stage that rewrote a guarded token out of authored form would drop its held advisory; no such path found |
| R1-F3.1 | `::file` own false guard, conversion in target template: no advisory, `--deny all` passes | fixed | `guarded_inclusion::held_advisory_file_own_guard_inactive` (no warnings, with or without deny-all); CLI `compose_call_warnings::an_unreached_guarded_target_reports_no_call_advisory_under_deny_all` exits 0 with `diagnostics: []`. Hold-disabled revert: inactive rows fail |
| R1-F3.2 | `::code` own guard: same | fixed | `held_advisory_code_own_guard_inactive` |
| R1-F3.3 | `::url` own guard: same | fixed | `held_advisory_url_own_guard_inactive` |
| R1-F3.4 | Enclosing block `when=`: same | fixed | `held_advisory_block_guard_inactive` |
| R1-F3.5 | Map `when=`, two items: same | fixed | `held_advisory_map_guard_inactive` (two items) |
| R1-F3.6 | Filter `when=`, two items: same | fixed | `held_advisory_filter_guard_inactive` (two items) |
| R1-F3.7 | Active controls (true guard, existing report): advisory delivered with location | fixed | `held_advisory_{file,code,block,map,filter}_*_active` and unquoted/mid-token rows: exactly one `expression/arguments/invalid-type` at the authored `year` argument (map/filter warn once); deny-all gives `BlockedDiagnostics` before the target is read. CLI: exit 0 with the warning at 10:26; `--deny all` exits 1 |
| R1-F3.8 | Whole quoted target `file_exists('https://')`, false guard: reserve advisory until reached | fixed | `held_advisory_whole_target_{inactive,active}` (`::code "{{ file_exists('https://') }}"`; `::file` refuses the extensionless result): `invalid-value` held when inactive, delivered at 12:24 when active |
| R1-F3.9 | `md graph`/validate copy precheck `passive_warnings` into earlier warnings | fixed | `held_advisory_reference_validation_reports_only_a_reached_target`: 0 held warnings for a false guard, 1 for a true one, for plain and reference-check requests (`reference/graph.rs` delivers on its Late branch) |
| R1-F3.10 | Approval discovery retains precheck `passive_warnings` | fixed | `held_advisory_approval_discovery_leaves_target_advisories_to_composition`: retained warnings after a failed walk hold no guarded-target advisory; an unguarded control keeps its one. Decision: discovery reads every target regardless of guard, so it never reports held advisories; composition reports them on reach (under `--deny`, after shell approval but before the target is read) |
| R1-F3.11 | Inline `{{ }}` (not a target) inside a false block, and guard conditions themselves: keep upfront | clean | `held_advisory_unguarded_targets_and_conditions_still_warn_upfront` (unguarded target blocked before reading; a `when=` call and a `{{ }}` in a false block still warn upfront); existing `blocking_policy::*`, `compose_call_warnings::*`, `shared_diagnostics::*`, `file_predicates::*` pass. Spec keeps condition diagnostics and existing type checks |
| R1-F4 | Constant-condition classification loses authored quoting and call syntax. Class: the constant-condition classifier works on a normalized form that erases authored distinctions (decoded escapes; explicit call vs operator lowered to the same node). Sweep: `grep -rn "is_constant\|constant_guard"` → 1 production entry (`evaluate_gate`, 4 call sites); parser synthesizes calls only for `&&` → `and` | fixed | All children fixed or clean. `constant_guard` decodes the authored quoted value with `decoded_value` (same `read_quoted_value_mapped` the scanner uses) before comparing; the warning location is still the authored condition range. `is_constant` works on `parse_spanned`: an `and` node counts as the `&&` operator only when its first argument starts where the node starts. Alternatives rejected: marking `&&` in the shared parser AST (public type change in another area), or matching `and(` text (wrong for `and(false, true) && true`) |
| R1-F4.1 | `::file when=`: false / escaped compare / `and(false, true)` → warn / warn / silent | fixed | `guarded_inclusion::constant_false_shape_file_{false,escaped_comparison,and_call}`: warn / warn / silent, with line/column, dry-run preview, and exact denial checked per row. Revert check: escaped and `and(...)` rows fail on the old code |
| R1-F4.2 | `::code when=`: same | fixed | `constant_false_shape_code_*` |
| R1-F4.3 | `::url when=`: same | fixed | `constant_false_shape_url_*` with `https://example.invalid/a.md`; network off by default, so a request would fail the test |
| R1-F4.4 | `::block when=`: same | fixed | `constant_false_shape_block_*` |
| R1-F4.5 | `::map when=`: same | fixed | `constant_false_shape_map_*` (declared collection) |
| R1-F4.6 | `::filter when=`: same | fixed | `constant_false_shape_filter_*` |
| R1-F4.7 | Exact `--deny condition/always-false`: exit 1 / 1 / 0 | fixed | In-process: all 18 owner × shape rows assert denial iff warning. CLI `user_event_occurrences::constant_false_shape_{false,escaped_comparison,and_call}*`: exit 1 / 1 / 0, warning at 3:26 in allowed and denied runs |
| R1-F4.8 | Claudine dry-run projection: warn / warn / silent | fixed | `entry_point_parity::constant_false_shape_{false,escaped_comparison,and_call}_*`: Claudine dry run exits 1 / 1 / 0 with rows warn / warn / none; live warnings match |
| R1-F4.9 | `&&`, reads, interpolation, repeated/pruned guards: clean controls | clean | Existing `constant_false_guard_*` (reads, interpolation, repeated/pruned, cached child, denial/preview) and CLI `constant_false_*` pass; new `constant_false_shape_file_operator_and` and `..._escaped_operator_and` confirm `&&` still warns; `is_constant` unit cases added (`!(false && true)`, `and(false, true) && true`, `true && and(false, true)`, …) |
| R1-F4.10 | Other `and`-call special-casers (template expressions, absence analysis, lazy binding): semantics, not authored-syntax classification | clean | `user_events/template/expressions.rs:467`, `expression/absence.rs:182`, `expression/functions/mod.rs:276-283` reason about evaluation, where `&&` and `and()` are equivalent; the AST type is unchanged |
| R1-F5 | Approval discovery suppresses target failures beyond the allowed lookup miss. Class: during approval discovery a recovery chosen by source position or by the target still containing interpolation excuses every target-evaluation failure instead of examining its typed cause. Sweep: `grep -F 'overlaps_any(tolerated'` → 2; `guarded_miss` → 3 (definition + 2 branches) | fixed | All children fixed or clean, including late rows R1-F5.13 and R1-F5.14. At the retry boundary (`inline/interpolation.rs`, both `rewrite_targets_guarded` and `rewrite_body`), a failure on a guarded target is skipped only when `excusable_target_failure` accepts its typed cause; `yields_no_value` excuses a guarded expression that is `null`, `""`, or reads an absent root/unbound collection local. Excused targets are recorded in crate-private `ComposeReport::excused_targets`; `guarded_miss` (`preflight/collect.rs`) accepts only `NoMatch` or a recorded excused target. Excusable causes: file-reference `NoMatch` (including `load_data`'s data-file miss, since an earlier command may create the file), `Unavailable`, `ObservationPending`, and a `Callback` judged by its source. Everything else (malformed data, parse, type, unknown function, refused remote, malformed reference, `ContextNotCaptured`) stays fatal |
| R1-F5.1 | Whole target → file discovery, malformed JSON, four guards: located data parse failure | fixed | `guarded_inclusion::guarded_discovery_malformed_data_whole_file_{own_guard,false_block,false_map,excluding_filter}`: `compose_preflight` returns one located `data/malformed` naming `bad.json`. Classifier forced to true: rows fail |
| R1-F5.2 | Whole target → code discovery: same | fixed | `guarded_discovery_malformed_data_whole_code_*` (4 guards) |
| R1-F5.3 | Whole target → URL discovery: same | fixed | `guarded_discovery_malformed_data_whole_url_*`: fails before URL resolution |
| R1-F5.4 | Template body → file discovery: same | fixed | `guarded_discovery_malformed_data_template_file_*` (4 guards) |
| R1-F5.5 | Template body → code discovery: same | fixed | `guarded_discovery_malformed_data_template_code_*` |
| R1-F5.6 | Template body → URL discovery: same | fixed | `guarded_discovery_malformed_data_template_url_*` |
| R1-F5.7 | Code and Markdown collector `guarded_miss` "contains interpolation" escape: removed | fixed | Blanket `raw_target.contains("{{")` removed from `guarded_miss`; both the `::code` and `::file`/`::url` branches consult recorded `excused_targets` |
| R1-F5.8 | Available false-guarded child containing `::file ""`: clean control (`directive/malformed`) | clean | `guarded_discovery_keeps_child_and_non_miss_resolution_failures`: false-guarded child with `::file ""` → `directive/malformed` |
| R1-F5.9 | False-guarded literal `https://` file target: clean control (`transclude/malformed-path`) | clean | Same test: false-guarded `::file https://` → `transclude/malformed-path` |
| R1-F5.10 | Guarded absent local target; existing ordinary child: clean control | clean | Existing guarded-absent tests, `compose::preflight::` child-command approval tests, and `network_approval::` pass |
| R1-F5.11 | Pending/created-data controls (target after a command writes data, file an earlier command creates): keep excused | clean | `load_data_runtime::guarded_inclusion_target_after_a_command_sees_its_write` and `guarded_inclusion_of_a_file_an_earlier_command_creates` pass via the recorded late-read path; new `guarded_discovery_excuses_a_whole_target_from_a_data_file_not_yet_written` (file/code/url × 4 guards) |
| R1-F5.12 | Map/filter copy discovery through the same retries | fixed | `guarded_discovery_reports_a_malformed_data_target_per_collection_copy`: in a map/filter over `[ok, bad]`, the `bad` copy fails with `data/malformed`; collection-expansion excused records merge with the main pass |
| R1-F5.13 | Found late: `dir: null` with `::url "{{ dir }}/notes.md" when="dir"` (quoted or unquoted) failed discovery with `transclude/malformed-url` because the null root rendered `/notes.md` | fixed | `yields_no_value` excuses a guarded template reading an absent root, using the evaluator's missing-root record; `guarded_inclusion_an_unquoted_mixed_target_with_a_null_root_is_silent_under_its_guard` now covers file/code/url, quoted and unquoted, under deny-all |
| R1-F5.14 | Found late: once typed causes were enforced, a guarded collection target such as `'./' + i + '.json'` rendered `./.json` before expansion (item local unbound) and failed with `UnsupportedFormat` | fixed | A read of an unbound collection local counts as "no value" in `yields_no_value`; `guarded_inclusion_a_collection_reads_only_the_targets_of_items_it_reaches` passes |

> **inventory complete:** 72 rows

### Outcome

**Complete.** Elapsed about 3 h 05 min (17:48 to 20:53).

Parent findings: 5 total = 5 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Ledger rows: 76 (72 inventoried plus 4 found late), that is 5 parent rows and 71 instance rows, all closed. No finding or child row is open.

Verification after the final change, on Linux:

- `just test` (darkmatter): 20,959 passed, 10 skipped, none at or above 5 s
- `just test` (claudine): 17,864 passed, 16 skipped, none at or above 5 s
- `just lint`: darkmatter and claudine both clean
- `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`: 0 stranded

A cross-OS check was required on two counts: the blast radius is more than three packages (the darkmatter library feeds darkmatter-cli, darkmatter-lsp, claudine, and claudine-cli), and the repair changes path-target tokenization and located diagnostics. Each run was a full `just cross-check <package> --os <os>`:

| Package | Windows | WSL | macOS |
| --- | --- | --- | --- |
| darkmatter | 14,756 passed; 3 slow | 14,823 passed; 1 slow | 14,824 passed; none slow |
| darkmatter-cli | 3,392 passed; 1 slow | 3,414 passed; none slow | 3,416 passed; none slow |
| darkmatter-lsp | 2,693 passed; 2 slow | 2,699 passed; 2 slow | 2,700 passed; none slow |
| claudine | 8,133 passed; none slow | 8,232 passed; 4 slow | 8,232 passed; none slow |
| claudine-cli | 7,909 passed; 778 slow | 9,311 passed; 1,109 slow | 9,310 passed; 1 slow |

No test failed on any OS.

Slow tests:

- **Tests added in this cycle.** On Windows, `entry_point_parity::constant_false_shape_false_warns_in_the_preview` took 5.2 s and `entry_point_parity::constant_false_shape_escaped_comparison_warns_in_the_preview` took 7.6 s inside the concurrent claudine-cli package run. Measured alone (`just cross-check claudine-cli --os windows constant_false_shape`), the three `constant_false_shape_*` tests took 3.10 s, 3.23 s, and 3.28 s. They are fast alone and slow only under package load, which is the per-test Claudine process-spawn cost on Windows. No code change was attempted for them.
- **Existing tests.** The other slow tests are ones this cycle did not add:
        - darkmatter on Windows: `user_event_catalog::*`, 3 tests, 5.3–6.7 s
        - darkmatter-cli on Windows: `schema_robustness_matrix::property_definition_column`, 5.6 s
        - darkmatter-lsp on Windows: `lifecycle_host_profile::resume_pacing::*`, 2 tests, about 5.3 s
        - darkmatter on WSL: `provider_network::incomplete_domain_is_fatal_on_all_three_surfaces`, 5.7 s
        - darkmatter-lsp on WSL: `edit_action_editor::claudine_*`, 2 tests, 5.9–7.0 s
        - claudine-cli Windows and WSL counts: these match the pre-existing groups the review lists
        - claudine on WSL: 4 unnamed tests
- **What was not done.** These existing slow tests were not attempted in this cycle and are reported here. Their before figures are the review's, and alone figures were not taken.

The gate logs are in `/tmp/r1-repair-guarded-20261212/`. An earlier gate run was stopped partway so that late row R1-F2.18 could be repaired. That run wrote its logs to `/tmp/r1gates/`, a directory that already held logs from an earlier job, and overwrote that job's darkmatter and claudine test and lint logs.
