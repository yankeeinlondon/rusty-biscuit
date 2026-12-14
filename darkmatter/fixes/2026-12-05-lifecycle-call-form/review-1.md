---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Claudine direct preparation replaces operand type errors with schema errors
    result: fixed
  - id: R1-F2
    priority: high
    description: Call error reports lose or misplace proven source locations
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-13T08:46:45-08:00
spec: 2026-12-05-lifecycle-call-form/spec.md
implemented: true
description: A **fix** review of `2026-12-05-lifecycle-call-form/spec.md`
fix: 2026-12-05-lifecycle-call-form/review-1.md
next: 2026-12-05-lifecycle-call-form/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-13T08:59:17-08:00"
---

# Lifecycle call form — review 1

The fix is not production ready. Calls execute through the existing lifecycle
machinery, and the motivating array write works. Two required diagnostic
behaviors remain incomplete. Both have a repair within the specification;
neither requires an author decision.

## Findings

### R1-F1 — high — Claudine direct preparation replaces operand type errors with schema errors

**Authority: spec**, “Errors and source locations”: an argument with the wrong
type uses `expression/arguments/invalid-type`; “Nested expressions keep their
own error codes.” The same registered diagnostics must be used in Darkmatter,
Claudine, and DMLS. A realistic mistake such as passing a number to
`merge_frontmatter`'s object parameter instead produces
`parameters/invalid-type` through Claudine's direct preparation.

**Defect class:** a schema rejection erases the expression error's structured
classification before the lifecycle's passive operand check can deliver it.

In the Claudine package,
[`prefer_removed_grammar`](claudine/lib/src/composition/schema/mod.rs:1204)
only retries parsing the lifecycle. Parsing detects counts and some
parser-owned literal types, but it succeeds for catalog operand errors.
Darkmatter's
[`Walker::refused_scalar`](darkmatter/lib/src/markdown/schemas/bound_operands.rs:894)
already detects these errors during schema validation, but retains their
message and a type/shape flag instead of the classified diagnostic. The
fallback consequently returns the generic schema error. The function's
comment promises more than its implementation delivers.

Reproduction, in a temporary directory with an isolated configuration and a
local `claude` stub:

```yaml
---
start:
  - merge_frontmatter('./x.md', 5)
---
Body
```

`claudine compose --claude --no-interactive doc.md` exits 1 with
`parameters/invalid-type` at `/start/0`. Replace the call with
`warn(keys(true))` or the pure-function action `keys(true)` and the same
classification loss occurs. The provider never launches. The equivalent
`md` fixture uses `composed` in place of `start` and reports
`expression/arguments/invalid-type`.

The sweep followed the shared rejection through each preparation/reporting
decision. `O` below means the outer catalog call
`merge_frontmatter('./x.md', 5)`; `N` means `warn(keys(true))`.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Claudine direct `compose` | O, N, and `keys(true)` | `parameters/invalid-type` | `expression/arguments/invalid-type` |
| R1-F1.2 | Claudine `inline-compose` | O and N, with valid `prompt: Body` | `parameters/invalid-type` | Expression type code |
| R1-F1.3 | A sequence's referenced `prompt:` document | O and N | `parameters/invalid-type` | Expression type code |
| R1-F1.4 | An inline group's own `start` stack | O and N | Expression type code; clean | Same |
| R1-F1.5 | A referenced group's own `start` stack | O and N | Expression type code; clean | Same |
| R1-F1.6 | A `prep` caller's `failure` handler | O and N in its target | Handler records `expression/arguments/invalid-type`; clean | Same |
| R1-F1.7 | Claudine direct dry-run JSON | O and N | Includes the expression type code; also the previously recorded schema row | Expression classification remains available; clean for this finding |
| R1-F1.8 | `md compose`, native `md` document | O, N, and pure `keys(true)` | Expression type code; clean | Same |
| R1-F1.9 | DMLS's operand checks | Outer wrong-type and nested wrong-type calls | Registered expression findings with operand ranges in the passing focused tests; clean | Same |
| R1-F1.10 | Claudine's parser-owned type rejection | `retry('x')`, direct/inline/prompt/container routes | Expression type code; clean | Same |
| R1-F1.11 | Claudine's catalog count rejection | Missing object; third surplus operand on `merge_frontmatter` | Registered missing/too-many codes; clean | Same |
| R1-F1.12 | Claudine's nested name rejection | `info(unknownfn(1))`, valid direct/inline/prompt/container documents | `expression/unknown`; clean | Same |

The outer object's invalid list, string, boolean, and explicit-null variants
were also checked: all produce the generic type code in direct Claudine
composition and the expression type code in native `md` composition. The
missing and surplus cases above show that this is not a general failure of
call admission. These are expression operands, so they do not add a new
configuration-field validator or file loader.

**Recommended repair:** preserve the existing passive call rejection through
schema-aware preparation, including its typed detail and authored operand
range. Reuse the shared checker rather than constructing a replacement code
from message text. Keep the existing mapping and bare-verb behavior. Extend
the invocation tests beyond the current `retry('x')` case to cover both a
catalog operand and a nested expression, through direct and inline
preparation and a referenced prompt. Update the inaccurate function comment
with the repair. The `prep` reproduction confirms that initialization timing
is a separate, existing behavior; this finding does not require changing it.

### R1-F2 — high — Call error reports lose or misplace proven source locations

**Authority: spec**, “Errors and source locations”: preserve the action's
position and, for `lifecycle/not-allowed/shell-call`, place “a caret on the
read when proven.” Also: “Map positions back to the original YAML text,
including quoted scalars, escapes, and block scalars.” Realistic shell calls
and referenced container errors have known authored positions that their CLI
reports do not retain.

**Defect class:** source-position information is widened or omitted while a
typed lifecycle call failure passes from its producer to a report.

There are two loss points in this class. Darkmatter's
[`resolve_shell_call`](darkmatter/lib/src/lifecycle/preflight/shell_walk.rs:267)
always sets a refusal's span to the entire operand, including when the
offending variable read is known. Its existing test merely asserts that this
span *contains* the read. Separately, Claudine's recovering sequence walk
stores failures in
[`recover_in_task`](claudine/lib/src/composition/sequence/preflight/check.rs:926)
before the final escaping-error enrichment in the graph walk can locate
them. In the shipped command, referenced container errors can therefore have
only a file name, even when the same parser's inline error has a precise
caret.

For a native `md` document containing:

```yaml
---
failed:
  - shell('echo ' + err.message)
---
Body
```

`md compose doc.md` reports `doc.md:3:11`, pointing at the opening quote of
`'echo '`. The proven read starts at column 21. A Claudine document using
`failure` instead of `failed` has the same result.

The sweep copied the implementation's `container_calls::placements` fixtures,
changing the event action only. `S` means
`success: ["shell('echo ' + seq.index)"]`; `A` means
`failure: ["proxy('./ok.md', 1)"]`. Each `claudine sequence` invocation was
non-interactive, refused before running a task, and launched no provider.
Every failing cell below retains the correct registered code; its defect is
the source location.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | `md` document shell approval | Plain, double-quoted, block, multiline block scalar | Caret at operand start: `3:11`, `3:12`, `4:11`, `5:7` | Read positions `3:21`, `3:22`, `4:21`, `5:17` |
| R1-F2.2 | Claudine document shell approval | Same four scalar forms | Same four incorrect operand-start positions | Same four read positions |
| R1-F2.3 | Root sequence events | S and A | S: file only; A: correct `3:23` caret | S: read at `3:22`; A clean |
| R1-F2.4 | Referenced YAML sequence events | S and A | Both file only | Read/extra-operand caret in `live.yaml` |
| R1-F2.5 | Referenced group events | S and A | Both file only | Read/extra-operand caret in `g.yaml` |
| R1-F2.6 | Selected group-catalog entry | S and A | Both file only | Read/extra-operand caret at `groups[1]` in `all.yaml` |
| R1-F2.7 | Inline sequence events | S and A | S: file only; A: correct `6:27` caret | S: read at `6:26`; A clean |
| R1-F2.8 | Inline group events | S and A | S: file only; A: correct `6:29` caret | S: read at `6:28`; A clean |
| R1-F2.9 | Sequence inside an inline group's task | S and A | S: file only; A: correct `9:33` caret | S: read at `9:32`; A clean |
| R1-F2.10 | Referenced task's sequence events | S and A | Both file only | Read/extra-operand caret in `t.yaml` |
| R1-F2.11 | Referenced Markdown sequence events | S and A | Both file only | Read/extra-operand caret in `child.md` |
| R1-F2.12 | DMLS static late-shell-read diagnostic | `shell('echo ' + err.message)` | Precisely covers `err.message`; clean | Same |
| R1-F2.13 | Direct `md` and Claudine call parsing | Malformed token, missing operand, surplus operand, computed `set` destination | Correct token/insertion-point/operand columns; clean | Same |
| R1-F2.14 | Direct call-shape failure | `info('a') + 1` | Scalar's line, without an interior caret; clean | Whole-scalar anchor, not an invented operand |

The DMLS result is pinned by
`lifecycle_call_form_each_refusal_is_one_classified_finding_at_its_span` and
`lifecycle_call_form_a_late_shell_read_keeps_its_cause_in_an_unselected_branch`,
both rerun successfully. Its implementation already finds the matching read
through `static_variable_reads`. Alias/tagged values retain their permitted
conservative location where an interior projection is not proven; they do
not require an escaping layer or new syntax.

**Recommended repair:** use the offending read's retained expression span
when producing a late-shell refusal, falling back to the operand only when
the read cannot be located. Enrich captured sequence-check failures against
the file that authored them before converting them to report diagnostics,
including failures recovered inside tasks. Retain the existing scalar
projection for quoted and block values. Add exact-range assertions through
the public preparation/reporting path and a representative shipped sequence
command, rather than only checking an error before the recovering walk
stores it. No new diagnostic code is needed.

## Implementation decisions (informational)

Two requested agents independently read the spec and implementation log in
parallel. The spec contains closed author rulings, not a blanket autonomy
clause. Its choices of root/list placement, positional-only operands,
literal `set` destinations, and byte-approved shells remain settled. No
recorded choice needs a human ruling or later author review under the
worth-the-author's-time test.

The following inventory covers the log's decision list and additional choices
and omissions recorded in its phase accounts. Unless tied to a finding
above, I recommend retaining them.

- Temporary old error codes in Phase 1, and active registration of the shell
  refusal before its producer was wired, were phase-order choices. Later
  phases completed both.
- Mapping-only options come from long-form keys minus positional keys.
  Including `resume.delay` and `resume.backoff` prevents a separate list
  drifting from the parser.
- Parser-owned literal type failures use expression type codes at parsing;
  old mapping classifications remain unchanged. R1-F1 concerns the missing
  catalog path, not this choice.
- Empty/interpolated literal `set` keys keep the existing invalid-key error
  and its `.set` property suffix. The reviewer invitation to reconsider that
  presentation does not require an author decision.
- Ignored actions discard their call payload, enforcing the spec's ban on
  inspecting or evaluating ignored operands.
- Dotted outer names are unknown verbs; dotted text without a call is not a
  bare verb. These are reasonable boundaries of the shared expression grammar.
- Call operands share their authored scalar's property path rather than
  invented mapping paths.
- Passive types retain parser-owned constraints and allow values converted
  to text in the existing communication/control positions.
- Outer passive argument errors additionally carry lifecycle `event` and
  `property`; nested expression errors retain their own record.
- Schema-time call checks omit frontmatter declarations and leave directive
  placement/order to preparation, avoiding a duplicate type-scope builder.
- A custom schema's enumerated bare verb keeps the schema's existing verdict.
- Inlined root-stack schemas change hover wording; updating the goldens is
  preferable to changing schema resolution merely to preserve wording.
- An executor mode distinguishes call operands from mapping templates;
  nested stacks return to their own operand mode.
- Unhandled absent shell reads use the existing missing-value refusal;
  handled absence remains valid, and non-string commands get a type error.
- A typed `PreflightError::LifecycleCall` preserves code, facts, and source
  information across host boundaries.
- Exact shell-call commands remain separate from template candidates, so a
  shape approval cannot authorize them.
- Sequence call stamps match path/position and prefer equal approval-time
  `with` values, with a first-match fallback. Missing stamps refuse launch;
  approved calls do not re-evaluate against later state.
- Loop documents prepare and approve calls per iteration rather than carrying
  document stamps across iterations; no pending-loop exception was added.
- Passive write prediction reads parsed stacks, grants no evidence for
  unparseable actions, and keeps row lookahead.
- Created-file accounting treats literal call operands as data and computed
  targets through the existing whole-expression inference route.
- A missing value that an enclosing guard proves present is late for a
  byte-approved call; container sites without guard facts retain their
  existing missing-value treatment.
- DMLS prefers precise call findings over duplicate generic schema findings.
- DMLS's late-shell check uses the shared static approval scope. Host-only
  roots such as `seq.index` and guarded missing reads remain checked by host
  preparation; exporting additional host-profile data was omitted. The spec
  does not require extending that artifact here.
- Outer-name completion offers effect/control/communication actions, excluding
  pure functions that have no useful action result, and inserts the name only.
- Conservative whole-value ranges remain for editor scalar forms without a
  proven interior projection. This is permitted; R1-F2 concerns positions
  already proven by retained spans and captured source text.
- Hidden public parser/classification helpers and `call_signatures` let DMLS
  share the library's rules instead of copying them.
- Capability examples are runnable YAML list items, retain catalog quoting,
  omit result arrows, and include a separate report-only shell group.
- Speech calls skip prewarming so their operands are not evaluated early.
- Preparation-error handling examples use a `prep` caller; the rejected
  document cannot handle its own preparation failure. Phase 5 completed the
  deferred invocation verification.
- Claudine prefers call-parser codes while retaining mapping/bare-verb schema
  codes. That scope is reasonable; its incomplete operand coverage is R1-F1.
- No invocation test forces outer overload ambiguity: shipped lifecycle
  overloads have distinct arities. Existing nested-expression ambiguity tests
  cover the reachable case.
- Existing initialization-before-nested-check behavior, duplicate dry-run
  lifecycle/schema rows, missing dry-run JSON line positions, and the shared
  `set_frontmatter` trailing-newline behavior were left unchanged. They are
  not new requirements inferred from the guides.
- Unknown-verb prose need not repeat the property already in structured
  detail and the marked excerpt.
- Unix-only recording-provider tests follow the existing fixture's platform
  contract; the `md` invocation tests ran on the other platforms. Cross-OS
  evidence is CI's responsibility for this readiness decision.
- Process-heavy invocation tests were split after measurement. Remote rigs
  ran before that test-only split; Linux rechecked the final layout. No
  additional remote run is required by this review.
- The earlier dry-run performance investigation is explicitly recorded as
  “attempt 1” for the shared schema-preparation cost. Under the closure rule
  accepting an existing recorded attempt however written, the reported
  call-form row in that same dry-run group does not create another
  missing-attempt finding. Its measurements remain reported below.

Staged documentation, skill publication, error registration, and remote
verification were completed in later planned phases. The remaining omitted
editor precision/profile extensions and unchanged behaviors above do not
require moving work to another spec. No decision is pending or reserved for
the author.

## Verification and coverage

The review ran these canonical L1 slices on Linux:

| Area | Filter | Result |
| --- | --- | --- |
| Darkmatter | `test(/lifecycle_call_form/) \| test(/^lifecycle::executor::tests::call_form::/)` | 94 passed; longest 2.196 s |
| Claudine | `test(/lifecycle_call_form/)` | 92 passed; longest 3.822 s |
| Claudine | `test(/^dry_run_initialized_files::lifecycle_call_form/)` | 9 passed; longest 4.272 s |

`just check-tier-coverage darkmatter` and
`just check-tier-coverage claudine` found no stranded tests. The changed
integration files are declared by their consolidated targets. No new test or
production code was added during review. Full package gates were recorded
by implementation; this review did not repeat them or run formatting.

| User-facing requirement | Strongest relevant evidence reviewed/rerun | Appropriate level |
| --- | --- | --- |
| Typed array/object operands; state visible to the next call; `set` snapshots | Executor/public preparation L1 and motivating CLI fixture | L1 |
| Root/list calls, rejected scalar branches, loop gates, directive order and event restrictions | Parser/schema L1; registered-host editor protocol L1 | L1 |
| Nested call checks, guards and invalidation, ignored `md` operands | Passive checker L1 and DMLS L1 | L1 |
| Exact shell approval, frozen bytes, both branches, rejected late reads | Shared preflight/executor L1 and real CLI with local fixtures | L1 |
| Child path context, mutation boundary, isolated state, inline/referenced groups, returning `prep` | Claudine invocation L1 | L1 |
| Passive initializer writes | Public dry-run API/CLI L1; nine additional cases rerun | L1 |
| Runnable capability examples for each displayed overload | Report/parser/type-checker L1 without effect execution | L1 |
| Editor completion, error-code/detail validation, passive behavior | DMLS provider and registered-host protocol L1 | L1 |
| Registered error codes and authored locations through shipped commands | L1 manual CLI comparisons; R1-F1/R1-F2 identify remaining gaps | L1 |

This fix introduces no keyboard-encoder, focus, scrolling, or terminal-color
requirement that would need L2/L3. Existing editor-launch rendering is not
changed by choosing a call instead of a mapping.

### Input robustness

The changed stack validators are exercised through the public schema and
preparation results: control call, absent field, explicit null, whole-field
number, mixed/all-invalid lists, empty string, and empty collections. Ordinary
absent/null stacks and empty containers retain their documented no-action
meaning; `cancelled: null`, invalid loop gates, and scalar branch bodies keep
their distinct refusals. Shared validators are tested once, with controls and
invalid wiring cases at the other event fields and container sites.

Plain, quoted, folded, and multiline call scalars exercise the existing YAML
loader. This work adds expression grammar, not another file-format loader;
document-level duplicate/trailing-content rules are not reimplemented.
The requested smell scan of parser/action construction and sequence grammar
found no new default, `Option`, filtered element, or swallowed load-bearing
parse that supplies a permissive empty action. R1-F1 concerns the code of a
rejection, not silent admission of its invalid input.

### Reported slow tests

No test in this review's slices reached 5 s. The implementation's earlier
Linux package-run measurements remain relevant; a focused slice does not
prove their package-run contention is gone.

| Reported test/group | Alone | Earlier package run | Recorded work / current review measurement |
| --- | --- | --- | --- |
| `dry_run_initialized_files::lifecycle_call_form_a_referenced_prompts_inclusion_of_a_call_initialized_file_is_not_checked::unrelated` | 3.86 s | 5.21 s | Phase 5 records no row-specific change. Phase 2 records the shared dry-run investigation as attempt 1: timings, comparison to the prior tree, and sampling of `DefaultPlan::compile`; no speed change or second attempt. Review slice: 4.018 s; no fresh full-package measurement. |
| `claudine_task_guards::task_guards_check_pid_arguments_and_group_when_stays_unknown` | Phase 4 reports the measured subgroup at 3.7–4.8 s | 5.13 s in Phase 5; 5.96 s earlier | Pre-existing; contention investigated, no change. Exact individual alone figure is not retained in the log. |
| `registered_error_codes::container_events::reads::task_file` | Same recorded subgroup range | 5.73 s | Pre-existing; no speed change. |
| Other Phase 4 DMLS cases: `claudine_task_guards::{task_guards_leave_data_when_untyped,task_guards_nested_lifecycle}`, `registered_error_codes::container_events::reads::{inline_group,catalog_file}`, and the two `lifecycle_host_profile::resume_pacing` cases | Measured subset 3.7–4.8 s | 5.0–5.9 s | Pre-existing; package startup contention reported; no change. |
| 239 other Claudine CLI tests in Phase 5, including 72 `dry_run_task_turn_writes`, 32 `dry_run_body_mode`, and 20 `dry_run_later_state` cases | Not individually retained | At least 5 s | Pre-existing; the log groups them rather than listing every name. This is a reporting limit, not a new finding. |
| New invocation test formerly combining motivating initializer/mapping checks, plus the proxy-surplus and outside-root cases | Final Linux slice 0.8–3.8 s as recorded | Motivating combined test 5.4 s on macOS; two sequence tests initially 5.3/6.0 s on Linux | Split into separate tests with fewer process runs; current invocation slice's longest test was 3.822 s. Earlier remote evidence preceded the final split. |

No review speed-up attempt was made, and no unmeasured improvement is claimed.

## Implementation record correction

Corrected the implementation log's broad statement that Claudine now reports
every refused call under its registered code. The dated 2026-12-13 note
records the actual direct/inline/prompt behavior, the clean `prep` handler
route, and how each was verified. This record correction is not an additional
finding or a human-review item. The specification was not edited.

## Repair

> **started at:** 2026-12-13T08:59:17-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Claudine direct preparation replaces operand type errors with schema errors — class: a schema rejection erases the classified passive-call diagnostic (code, typed detail, operand range) before it reaches the host's report. Sweep: callers of `prefer_removed_grammar` (2), consumers of `RefusedScalar` (1: `report_refused_scalars`), grep of `parameters/invalid-type` mappings | fixed | all 21 child rows are fixed or clean, including 5 found late (F1.17–F1.21) |
| R1-F1.1 | Claudine direct `compose`, O/N/`keys(true)` → `expression/arguments/invalid-type` (and nested codes) | fixed | `prefer_removed_grammar` (claudine `composition/schema/mod.rs`) now runs the shared `lifecycle::reject_incompatible_calls` when the lifecycle parses and prefers its `LifecycleCallRejected`. Pinned by `lifecycle_call_form_invocation::lifecycle_call_form_refused_{catalog_operand_type,nested_operand_type,pure_function_operand_type}` and the compose leg of `lifecycle_call_form_routes_refuse_a_{catalog,nested,pure_function}_operand_type`. Manual run: `claudine compose --claude --no-interactive` reports `expression/arguments/invalid-type` at `doc.md:3:33`, and the stub never launches. With the fix disabled, the new tests fail. |
| R1-F1.2 | Claudine `inline-compose`, O/N → expression type code | fixed | inline-compose leg of the three `routes_*` tests; the library test's "inline" mode |
| R1-F1.3 | Sequence's referenced `prompt:` document (`jit.rs` pre-validate/prepare, `prepare_values_with_schema` from `sequence/document.rs`) → expression type code | fixed | sequence `prompt:` leg of the three `routes_*` tests: the expression code is the first error in the report. `prepare_values_with_schema` shares `prepare_with_schema`. |
| R1-F1.4 | Inline group's own `start` stack → expression code | clean | `lifecycle_call_form_container_call_the_check_refuses_is_rejected_end_to_end` passes. This route uses `reject_incompatible_container_calls` and never reaches the schema fallback. |
| R1-F1.5 | Referenced group's own `start` stack → expression code | clean | same test and reason as F1.4 |
| R1-F1.6 | `prep` caller's `failure` handler records expression code | clean | the `checked_*` invocation tests assert that the handler records `expression/arguments/invalid-type start[0]` (or the nested code alone), then `finalize` |
| R1-F1.7 | Claudine direct dry-run JSON keeps the expression classification | clean | every `assert_refused`/`checked_*` test asserts exactly one dry-run row with the expression code, located in `target.md` |
| R1-F1.8 | `md compose` native document → expression code | clean | outer, pure, and nested rows added to `compose_lifecycle::lifecycle_call_form_a_refused_call_runs_no_handler_and_changes_nothing`; all pass |
| R1-F1.9 | DMLS operand checks → registered expression findings with operand ranges | clean | `lifecycle_call_form_operands_are_checked_and_the_outer_verb_is_no_function` and `lifecycle_call_form_an_outer_verb_rejection_carries_the_action_facts` pass; DMLS slice `test(/^diagnostics::frontmatter::/)` 64/64. `ValidationReport` is unchanged, so DMLS cannot double-report. |
| R1-F1.10 | Claudine parser-owned type rejection `retry('x')` → expression type code on every route | clean | `lifecycle_call_form_refused_type_mismatch` (prep, direct, dry run) and `lifecycle_call_form_routes_refuse_a_parser_owned_type` (compose, inline, sequence) |
| R1-F1.11 | Claudine catalog count rejection (missing / surplus) → registered codes | clean | `lifecycle_call_form_refused_missing_argument`, `lifecycle_call_form_refused_surplus_argument` |
| R1-F1.12 | Claudine nested name rejection `info(unknownfn(1))` → `expression/unknown` | clean | `lifecycle_call_form_routes_refuse_a_nested_unknown_function` (compose, inline, sequence) |
| R1-F1.13 | Second `prefer_removed_grammar` caller `pre_validate_with_origin` (interactive pre-validation for direct compose and sequence prompts) → same classified code as preparation | fixed | same function serves `pre_validate_with_origin`; the library test's "pre-validation" mode (`pre_validate_schema_for_mode`, all five operand variants); the `routes_*` documents have no `initialize`, so the CLI pre-validates them |
| R1-F1.14 | Darkmatter `Walker::refused_scalar` / `report_refused_scalars` keep message+flag only, so a library compose with a schema (no CLI pre-check) reports `parameters/invalid-type` → classified expression diagnostic available | fixed | Decision: the compose schema stage (`markdown/compose/schema_validation.rs` `lifecycle_call_refusal`) runs the shared parser and call check when frontmatter validation fails, and raises `MarkdownError::LifecycleCall { error, diagnostic }` carrying the classified record. Rejected alternatives: carrying the rejection inside simplified-schema's `ValidationProblem` (a type change in another crate, about 50 struct literals); keeping the schema verdict (contradicts the spec's same-diagnostics rule). Pinned by `lifecycle_call_form_schema::lifecycle_call_form_a_composed_documents_mistyped_operand_keeps_its_expression_code`, `..._missing_operand_keeps_its_expression_code`, and control `lifecycle_call_form_a_mapping_forms_wrong_type_keeps_its_schema_code`. With the check disabled, the expression-code tests fail. The error source chain is now `MarkdownError` → `LifecycleError` → `ExpressionError`. |
| R1-F1.15 | `prefer_removed_grammar` doc comment overclaims `expression/arguments/*` coverage → comment matches behavior | fixed | the doc comment now describes the parser refusal plus the passive call check, run without a schema; the `.claude/skills/claudine/SKILL.md` paragraph was updated to match |
| R1-F1.16 | Outer object operand variants (list, string, boolean, explicit null) in direct Claudine compose → expression type code | fixed | `composition::lifecycle::tests::lifecycle_call_form_schema::lifecycle_call_form_a_mistyped_object_operand_keeps_its_expression_code_through_schema_preparation`: `[1, 2]`, `'text'`, `true`, `null`, `5` × direct/inline/pre-validation each give `expression/arguments/invalid-type` at `start[0]`, located on the operand |
| R1-F1.17 | Found late: `md compose root.md` with `::file ./child.md` whose `composed:` holds `merge_frontmatter('./x.md', 5)` reported `parameters/invalid-type` at `child.md:3:5` → expression code at the operand | fixed | same schema-stage repair as F1.14; `compose_lifecycle::lifecycle_call_form_a_transcluded_childs_mistyped_operand_keeps_its_expression_code` asserts `child.md:3:33`, and `x.md` is unchanged |
| R1-F1.18 | Found late: `md schema validate` reported a refused call as `kind: type` with no registered code, at the scalar start (column 5) → registered code at the operand | fixed | `DarkmatterSchemas::lifecycle_call_refusals` (new `markdown/schemas/call_refusal.rs`) reuses the compose stage's judge. The validate command replaces the schema problems on each refused scalar with one row carrying `code`, `detail`, and the operand line/column (text: `[code]`). Tests: `lifecycle_call_form_validation_classifies_a_refused_call_at_its_operand`, control `lifecycle_call_form_validation_leaves_a_mapping_forms_problem_alone`, CLI `lifecycle_schema_fallback::lifecycle_call_form_schema_validate_reports_a_refused_call_at_its_operand`. Docs: `darkmatter/docs/cli/schema.md` "Refused lifecycle calls"; output schema description updated. |
| R1-F1.19 | Found late: `md schema validate` reclassified only the first refused call → every refused call classified | fixed | `lifecycle::validate::every_rejected_call` (shares its loop with `reject_incompatible_calls_at`) plus per-event parsing when the whole document refuses. Tests: `lifecycle_call_form_validation_classifies_every_refused_call` (three calls across `composed` and `failed`), `..._classifies_a_parser_refusal_beside_a_checker_refusal`, CLI `lifecycle_call_form_schema_validate_reports_every_refused_call` (3:33, 4:15, 6:10). One case stays unclassified: the parser stops at the first refused call in a stack, and the docs say so. A later refused call in the same event as a shape or count error keeps its located `parameters/*` problem. It is reported, not admitted, and the document is already refused with a registered code. Making the parser recover past an error is a large change next to that harm. |
| R1-F1.20 | Found late: a transcluded child with too few or too many operands under `md compose` reported `parameters/invalid-value` → `expression/arguments/missing` / `too-many` | fixed | the compose stage also raises the parser's `LifecycleError::Call` through the generalized `MarkdownError::LifecycleCall`; `compose_lifecycle::..._transcluded_childs_missing_operand_...` (`child.md:3:31`) and `..._surplus_operand_...` (`edit('a.md', true)`, `child.md:3:18`) |
| R1-F1.21 | Found late: a Claudine root that transcludes a child with the refused call under `composed:`/`start:`/`finalize:` is accepted | clean | Claudine supplies no baseline schema for a transcluded child, so no lifecycle key there is validated, mapping form included (probe run and removed). A child's events never run under Claudine, so the call form gives the same result as the equivalent mapping, which is what the spec requires. Not a call-form defect. |
| R1-F2 | Call error reports lose or misplace proven source locations — class: source-position information is widened or omitted while a typed lifecycle call failure passes from its producer to a report. Sweep: every `LifecycleCallFailure.span` producer in `lifecycle/preflight` and `parse.rs`/`action_shape.rs`; every `CheckFailure` capture in Claudine `sequence/preflight` | fixed | all 24 child rows are fixed or clean |
| R1-F2.1 | `md` document shell approval, plain/double-quoted/block/multiline → carets `3:21`, `3:22`, `4:21`, `5:17` | fixed | `resolve_shell_call` now takes the read's span, falling back to the operand. `diagnostic_excerpts::a_late_shell_call_read_is_located_at_the_read_inside_its_scalar` asserts 3:21, 3:22, 4:21, 5:17; `compose_lifecycle_approval::lifecycle_call_form_a_late_shell_call_read_is_reported_at_the_read` runs `md compose` and asserts `doc.md:3:21` and `doc.md:4:21` |
| R1-F2.2 | Claudine document shell approval, same four forms → same read positions | fixed | same producer; `lifecycle_call_form_invocation::lifecycle_call_form_late_shell_read_{plain,double_quoted,block,multiline_block}` run `claudine compose` with `failure:` and assert 3:21, 3:22, 4:21, 5:17 |
| R1-F2.3 | Root sequence events S → read caret `3:22`; A stays `3:23` | fixed | `check_sequence_tree`'s `finish` locates every recovered failure with `located_call_failure` against the authoring file's held text. The CLI `push_error_context` publishes a located call failure from its wrapper. Root S/A pinned by `lifecycle_call_form_sites_tests::lifecycle_call_form_checked_*` (18 tests: root plus 8 placements × S/A, exact file, line, column, and caret); with the enrichment disabled, they fail. |
| R1-F2.4 | Referenced YAML sequence events S/A → caret in `live.yaml` | fixed | `lifecycle_call_form_checked_*` referenced-sequence S/A; shipped `lifecycle_call_form_a_sequence_reports_a_referenced_late_shell_read_at_the_read` prints `live.yaml:3:22` and launches nothing |
| R1-F2.5 | Referenced group events S/A → caret in `g.yaml` | fixed | `lifecycle_call_form_checked_*` referenced-group S/A |
| R1-F2.6 | Selected group-catalog entry S/A → caret at `groups[1]` in `all.yaml` | fixed | `lifecycle_call_form_checked_*` group-catalog S/A |
| R1-F2.7 | Inline sequence events S → `6:26`; A stays `6:27` | fixed | `lifecycle_call_form_checked_*` inline-sequence S/A |
| R1-F2.8 | Inline group events S → `6:28`; A stays `6:29` | fixed | `lifecycle_call_form_checked_*` inline-group S/A |
| R1-F2.9 | Sequence inside inline group's task S → `9:32`; A stays `9:33` | fixed | `lifecycle_call_form_checked_*` inline-group-task S/A |
| R1-F2.10 | Referenced task's sequence events S/A → caret in `t.yaml` | fixed | `lifecycle_call_form_checked_*` referenced-task S/A |
| R1-F2.11 | Referenced Markdown sequence events S/A → caret in `child.md` | fixed | `lifecycle_call_form_checked_*` referenced-Markdown S/A |
| R1-F2.12 | DMLS static late-shell-read diagnostic covers `err.message` | clean | `lifecycle_call_form_each_refusal_is_one_classified_finding_at_its_span`, `lifecycle_call_form_a_late_shell_read_keeps_its_cause_in_an_unselected_branch` pass; the Darkmatter producer now mirrors this DMLS lookup |
| R1-F2.13 | Direct `md`/Claudine call parsing carets (malformed, missing, surplus, computed `set`) | clean | `a_lifecycle_call_form_failure_is_located_inside_its_scalar` and the `refused_calls!` CLI cases pass; parse producers (`parse.rs` `call_action`, `action_shape.rs` `build_call_action`) are untouched |
| R1-F2.14 | `info('a') + 1` call-shape → whole-scalar anchor | clean | `lifecycle_call_form_refused_call_shape` passes; the shape failure keeps `span: None` (whole-scalar anchor) |
| R1-F2.15 | `resolve_shell_call` refusal for an approval-unavailable read (`BindingError::Unavailable`) → span of the read | fixed | the read is re-found by path with `static_variable_reads(operand)`; `lifecycle::preflight::tests::lifecycle_call_form_a_late_read_refuses_a_shell_call_even_in_an_unselected_branch` now asserts the exact range instead of containment |
| R1-F2.16 | `resolve_shell_call` refusal for a task-deferred late root (`first_read_of`) → span of the read | fixed | `first_read_of` returns `(path, span)`; new `lifecycle_call_form_a_task_deferred_read_refuses_a_shell_call_at_the_read` |
| R1-F2.17 | `resolve_shell_call` refusal for a guard-proven late read → span of the read | fixed | uses the `read.span` already in hand; `lifecycle_call_form_a_missing_read_a_guard_proves_present_is_late_for_a_shell_call` now asserts the exact range |
| R1-F2.18 | `resolve_shell_call` non-string command type refusal → whole operand | clean | the operand itself is the offending value; new `lifecycle_call_form_a_shell_call_that_is_not_a_string_is_located_at_its_whole_operand` pins it |
| R1-F2.19 | Claudine `check.rs` `recover_root` (root events) stores unlocated failure → located against authoring file | fixed | `recover_root` stores into `root_failures`, which `finish` locates; covered by the root S/A tests |
| R1-F2.20 | `recover_in_task` (incl. `unread_referenced_root_failures` route) → located | fixed | `recover_in_task` (and `unread_referenced_root_failures`) stores into `tasks[].failures`, which `finish` locates; referenced, inline, and Markdown rows cover it |
| R1-F2.21 | `recover_container_events` (referenced sequence and group events) → located | fixed | `recover_container_events` delegates to `recover_in_task`; covered by the referenced-sequence and group rows |
| R1-F2.22 | Other `CheckFailure` captures: `record_item_failure`, admission `Err`, `recover_markdown_owner`, `check_sequence_tree` `fail`/`root_plan`/`unread_list` → call failures located | fixed | every capture site stores into `root_failures` or `tasks[].failures`, and all of `check_sequence_tree`'s returns (including the early `reject_non_sequence_kind` and unread-plan returns) pass through `finish` |
| R1-F2.23 | `claudine check` shares the report path → same carets as `claudine sequence` | fixed | `claudine sequence --dry-run` JSON: `lifecycle_call_form_a_sequence_dry_run_reports_a_referenced_late_shell_read_at_the_read` (`live.yaml` 3:22); the real-run preflight report: `lifecycle_call_form_a_sequence_reports_a_referenced_late_shell_read_at_the_read`. Both routes go through `document_check::Check::push_error_context`. |
| R1-F2.24 | `md` report `capture_properties` uses `failure.span` as given → precise once producer is fixed | fixed | `md compose`'s `shell_walk_failure` → `WithAuthoredSource` uses the producer's span, so the F2.1 tests cover it |

> **inventory complete:** 42 rows

### Outcome

**Complete.** Elapsed: 3 h 21 min (08:59 to 12:20).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Child rows: 45 (40 inventoried, 5 found late), each fixed or clean. Nothing remains open.

Final verification (Linux, after the last change):

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` | 21301 passed, 10 skipped; 5 slow |
| `just test` in `claudine/` | 17994 passed, 16 skipped; 248 slow |
| `just lint` in `darkmatter/` and `claudine/` | both pass |
| `just check-tier-coverage darkmatter` and `claudine` | 0 stranded |

A cross-OS check was required: diagnostics that carry paths changed, and five packages changed (`darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, `claudine-cli`). Each package ran its full L1 suite on each rig with `just cross-check`:

| OS | Result |
| --- | --- |
| macOS (`bolt`) | All five passed: 15130, 3430, 2722, 8298, 9374. The first claudine leg was lost when the host dropped SSH (exit 255) and was rerun in full. |
| Windows (`build-win`) | All passed except one claudine test, `branch_admission::a_capped_group_keeps_at_most_cap_branches_alive_and_builds_one_per_leg`, which failed in the package run and passed alone (1.8 s). |
| WSL2 (`build-wsl`) | All passed except two DMLS tests, `affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_{edit,close}`, which timed out at about 14 s in the package run and passed alone (3.2 s each). |

The three tests that failed only in package runs are load-sensitive; none of them exercises code this repair changed.

Slow tests: none of the tests this repair added reached 5 s. Every slow test is in a group the review already records as pre-existing, with its earlier attempt noted, so this cycle made no new attempt:

- Linux darkmatter: the five DMLS cases from the review's table, 5.3 to 5.7 s.
- Linux claudine: 248 tests, mainly `dry_run_task_turn_writes` (154 counted), `dry_run_body_mode`, `dry_run_later_state`, and `dry_run_initialized_files`.
- Windows and WSL `claudine-cli`: 1914 and 2045 tests, the known process-spawn cost on those hosts.

Per-test names for the other rigs were not captured in this run.
