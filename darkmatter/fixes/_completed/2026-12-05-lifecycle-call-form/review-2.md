---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-13T12:20:56-08:00
spec: 2026-12-05-lifecycle-call-form/spec.md
implemented: false
description: A **fix** review of `2026-12-05-lifecycle-call-form/spec.md`
fix: 2026-12-05-lifecycle-call-form/review-2.md
previous: 2026-12-05-lifecycle-call-form/review-1.md
---

# Lifecycle call form — review 2

The fix is production ready. Both previous findings are verified fixed across
all 45 child rows in the repair ledger. No new finding, remaining defect, or
decision requiring the author was identified.

The review checked the specification's accepted call sites, typed evaluation,
state and file writes, shell approval, diagnostic contracts, editor support,
and capability examples. The author's decisions about scalar roots, list-only
branch calls, positional operands, literal `set` destinations, and approval of
exact shell command bytes remain unchanged. The previous review contains no
pending human ruling.

## Previous Finding Verification

The repair's results were treated as claims. Verification combined source
inspection, rerunning public preparation/reporting tests and shipped-command
tests, and independent temporary-document CLI checks. The instance tables
below account for every child row, including the siblings discovered during
repair and the routes that were already clean.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Claudine direct preparation replaces operand type errors with schema errors | R1-F1.1–R1-F1.21; all 21 checked below | **verified fixed** | Claudine's schema fallback now invokes the shared passive call checker. Darkmatter's composition schema stage retains the classified lifecycle refusal; `md schema validate` projects its code, facts, and operand position. Direct, inline, referenced-prompt, child-composition, and editor checks pass. | Nothing. The documented parser recovery limit remains an accepted bounded behavior, described below. |
| R1-F2 — Call error reports lose or misplace proven source locations | R1-F2.1–R1-F2.24; all 24 checked below | **verified fixed** | Shell refusals retain the offending read's span. The recovering sequence walk locates failures against captured authoring text before reporting; the CLI preserves that wrapper. Exact-position tests pass for all nine sequence/group placements and all four document scalar forms. | Nothing. Conservative positions for aliases and other unproven projections remain intentional. |

### Expression classification: required instances

The relevant Claudine tests are in
[the invocation suite](claudine/cli/tests/l1/lifecycle_call_form_invocation.rs),
[schema-aware preparation](claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_schema.rs),
and [container checks](claudine/lib/src/composition/sequence/preflight/tests/container_calls.rs).
The end-to-end inline/referenced group controls are in
[container preparation](claudine/lib/src/composition/lifecycle/tests/lifecycle_call_form_containers.rs).
The Darkmatter public API controls are in
[the schema suite](darkmatter/lib/tests/l1/lifecycle_call_form_schema.rs),
with shipped-command checks in
[composition](darkmatter/cli/tests/l1/compose_lifecycle.rs) and
[schema validation](darkmatter/cli/tests/l1/lifecycle_schema_fallback.rs).

Each row below was checked and has no remaining defect. “Expression type
code” means `expression/arguments/invalid-type`, with the nested expression's
own classification retained when it is the source of the error.

| Child ID | Required site or behavior | Verification evidence and observed result |
| --- | --- | --- |
| R1-F1.1 | Direct Claudine composition: wrong outer, nested, and pure-function operands | `lifecycle_call_form_refused_{catalog_operand_type,nested_operand_type,pure_function_operand_type}` and the corresponding route tests pass. Independent `--no-interactive` runs of all three report the expression type code and launch no provider. |
| R1-F1.2 | Inline composition: wrong outer and nested operands | All three operand route tests pass through `inline-compose`; independent runs with `prompt: Body` give the expression type code. |
| R1-F1.3 | Sequence's referenced prompt document | The same route tests run `sequence` against `prompt: ./target.md`: the expression code precedes other report rows, and no provider launches. Both schema preparation entry points share the repaired fallback. |
| R1-F1.4 | Inline group's own event stack | Container rejection test passes; this path uses the container call checker rather than the schema fallback. Independent sequence CLI probes of both outer and nested wrong-type calls also report the expression type code without launching a provider. |
| R1-F1.5 | Referenced group's own event stack | Same container test passes for the referenced group. Independent CLI probes of both outer and nested wrong-type calls retain the expression type code without launching a provider. |
| R1-F1.6 | `prep` caller's failure handler | The three refused-operand invocation cases assert the recorded expression code, outer property where applicable, and following `finalize`. Initialization timing is unchanged. |
| R1-F1.7 | Direct dry-run JSON | Those cases also assert exactly one row with the expression code and target file; dry run leaves the target unchanged. Existing additional schema rows are outside this finding. |
| R1-F1.8 | Native `md compose` | The refusal invocation matrix covers outer, nested, and pure-function operand errors; all retain the expression type code. |
| R1-F1.9 | DMLS operand checks | `lifecycle_call_form_operands_are_checked_and_the_outer_verb_is_no_function` and `lifecycle_call_form_an_outer_verb_rejection_carries_the_action_facts` pass. The neighboring frontmatter diagnostic suite also passes. |
| R1-F1.10 | Parser-owned literal type rejection | `retry('x')` refusal and route tests pass through direct, inline, referenced-prompt, handler, and dry-run paths. |
| R1-F1.11 | Catalog missing/surplus arguments | Missing/surplus invocation cases retain `expression/arguments/missing` and `expression/arguments/too-many`; parser count checking is unchanged. |
| R1-F1.12 | Unknown nested function | The route test for `info(unknownfn(1))` reports `expression/unknown` through direct, inline, and referenced-prompt preparation. |
| R1-F1.13 | Launch pre-validation's schema fallback | The public preparation matrix exercises its pre-validation mode; documents without `initialize` in the route tests also exercise launch pre-validation. |
| R1-F1.14 | Library composition with a baseline schema | Public composition tests retain the expression code for catalog, nested, and pure-function operand errors, and the missing-argument code for arity; mapping control keeps its schema code. The schema stage calls the same lifecycle judge. |
| R1-F1.15 | Fallback comment and repository skill | Inspected the updated comment on Claudine's `prefer_removed_grammar` and its skill: both describe the parser plus passive call checker without claiming schema declarations are available there. |
| R1-F1.16 | Object operand's other invalid types | Public direct/inline/pre-validation matrix passes for number, array, string, boolean, and null, each at the authored operand. |
| R1-F1.17 | Transcluded child's mistyped operand | CLI test and independent `md compose` run report `expression/arguments/invalid-type` at `child.md:3:33`. The test also checks that the target is unchanged. |
| R1-F1.18 | `md schema validate` classification and position | Public refusal projection and JSON/plain CLI tests pass. Independent CLI output has the expression code and operand position. Mapping-form problems retain their existing representation. |
| R1-F1.19 | Multiple refused calls | Public API and CLI tests classify three mistyped calls within and across events. Independent JSON check confirms positions `3:33`, `4:15`, and `6:10`. A parser refusal in one event does not suppress another event's checker refusal. |
| R1-F1.20 | Transcluded child's missing/surplus operands | Shipped-command tests retain the missing/surplus codes and the insertion-point/extra-operand positions; the schema stage handles the parser's typed refusal as well as checker refusals. |
| R1-F1.21 | Claudine transclusion without a child baseline | Inspected the composition boundary and ran call/mapping controls: a root transcluding a child with the invalid `start` operand succeeds with the local provider stub in both forms, and the child performs no write. Its lifecycle is not run by Claudine. This row was already clean. |

The schema-validation recovery limit recorded during repair is retained:
when a call fails parsing or argument-count admission, only the first such
call in that event receives the lifecycle classification; later invalid
scalars still have located schema problems. The document is refused. Other
events and multiple checker-detected operand errors are classified. The
[schema command guide](darkmatter/docs/cli/schema.md#refused-lifecycle-calls)
states that limit. This does not warrant adding a recovering parser in this
fix or reopening the earlier accepted boundary.

### Source locations: required instances

The exact-location matrix is in
[Claudine's sequence preparation tests](claudine/lib/src/composition/sequence/preflight/tests/lifecycle_call_form_sites.rs).
It uses the same placement fixtures as the original finding and checks the
file, line, column, and captured caret through the recovering public check
and report path. The document checks use
[Darkmatter's diagnostic excerpts](darkmatter/lib/tests/l1/diagnostic_excerpts.rs)
and the two hosts' invocation suites.

Each row below was checked and has no remaining defect. The sequence matrix
tests both `shell('echo ' + seq.index)` and `proxy('./ok.md', 1)` at every
placement, so repairing late-read positions also preserves parser errors.

| Child ID | Required site or behavior | Verification evidence and observed result |
| --- | --- | --- |
| R1-F2.1 | Native `md` shell approval, four scalar styles | Exact excerpt test passes for plain, double-quoted, block, and multiline block forms at `3:21`, `3:22`, `4:21`, and `5:17`. CLI tests and independent plain/multiline probes agree. |
| R1-F2.2 | Claudine document approval, same four forms | Four `lifecycle_call_form_late_shell_read_*` invocation tests pass at those same read positions and assert no provider launch. |
| R1-F2.3 | Root sequence events | Both root matrix tests pass: read `3:22`, extra operand `3:23`. |
| R1-F2.4 | Referenced YAML sequence | Both referenced-sequence matrix tests pass in `live.yaml`; real-run and dry-run CLI checks also report `3:22` for the late read. |
| R1-F2.5 | Referenced group | Both referenced-group matrix tests pass in `g.yaml`. |
| R1-F2.6 | Selected group-catalog entry | Both catalog-entry matrix tests pass at the selected entry's authored position in `all.yaml`. |
| R1-F2.7 | Inline sequence | Both inline-sequence matrix tests pass: read `6:26`, extra operand `6:27`. |
| R1-F2.8 | Inline group | Both inline-group matrix tests pass: read `6:28`, extra operand `6:29`. |
| R1-F2.9 | Sequence in inline group's task | Both leg-sequence matrix tests pass: read `9:32`, extra operand `9:33`. |
| R1-F2.10 | Referenced task's sequence | Both referenced-task matrix tests pass in `t.yaml`. |
| R1-F2.11 | Referenced Markdown sequence | Both Markdown-sequence matrix tests pass in `child.md`. |
| R1-F2.12 | DMLS late-read range and cause | Exact diagnostic-range and unselected-branch/cause tests pass, covering `err.message` rather than the whole argument. |
| R1-F2.13 | Direct parser refusals | Diagnostic excerpt and invocation tests pass for malformed syntax, missing and extra operands, and computed `set` destinations. |
| R1-F2.14 | Valid expression that is not one action call | `info('a') + 1` remains a call-shape refusal with a scalar anchor and no invented interior span; invocation test passes. |
| R1-F2.15 | Approval-unavailable binding read | Shared preflight test now asserts the exact read range; source lookup matches the unavailable path to the retained operand tree. |
| R1-F2.16 | Task-deferred root | Shared preflight test asserts the read range; `first_read_of` returns both the path and its authored span. |
| R1-F2.17 | Guard-proven late read | Preflight test asserts the exact range, supplied from the static read already being inspected. |
| R1-F2.18 | Non-string shell command | Preflight test confirms that the whole operand remains the correct range for a type refusal. |
| R1-F2.19 | Root recovery capture | Inspected `recover_root` storage and `finish`; root failures pass through the common location enrichment. Root matrix tests exercise the result. |
| R1-F2.20 | Task recovery, including unread referenced roots | Inspected task-failure storage and common finalization; referenced, inline, and Markdown matrix tests check the resulting records. |
| R1-F2.21 | Referenced-container event recovery | Delegates to task recovery and the same finalization; referenced sequence/group matrix tests pass. |
| R1-F2.22 | Remaining recovering-walk captures and early returns | Inspected all `CheckFailure` storage and `check_sequence_tree` return paths: errors go into root/task failures, and every return calls `finish`. It uses retained root/document/graph text without reopening the file. |
| R1-F2.23 | Shared CLI check/report consumer | Inspected `Check::push_error_context`: a located lifecycle failure is reported from its wrapper before generic unwrapping. Real sequence and JSON dry-run tests both preserve the referenced file and exact read position. |
| R1-F2.24 | `md` report's authored-source projection | Inspected `shell_walk_failure` and `capture_properties`; they consume the producer's corrected span. Public excerpt tests and CLI probes verify the final position. |

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No finding recurs in this review. The additional classification and reporting
sites discovered during the first repair are verified above under their
existing ledger IDs; none is a newly discovered sibling or a partial repair.

## Spec review and verification

The parser retains the shared expression tree and authored spans instead of
rewriting calls as YAML or interpolation. Action construction uses the shared
signature and positional-shape definitions. Execution distinguishes expression
operands from mapping templates while dispatching through the existing state,
file, communication, and control paths. Shell calls run stamped command bytes;
neither later state nor a mapping's shape approval can replace those bytes.

| User-facing requirement | Evidence checked | Verification level |
| --- | --- | --- |
| Typed arrays/objects, fixed and overloaded verbs, nested variadic expression, communication and control actions | Parser/executor equivalence cases and motivating initializer CLI tests pass. | L1 |
| State visible to later calls; literal `set` destination and shared state-write checks | Typed-state executor tests and computed-destination refusal pass. Independent CLI snapshot comparison described below confirms the multi-write distinction. | L1 |
| Event roots, list items, nested branches, loop gates, sequence/group roots; rejected scalar branch values | Public schema/preparation matrices, container tests, and registered-host editor tests pass. Mapping forms and sequence `side_effect:` restrictions are preserved. | L1 |
| Host restrictions, directive ordering, returning `prep`, ignored `md` actions | Parser, passive checker, executor, and invocation cases pass; ignored actions retain no operand payload to evaluate. | L1 |
| Both branches checked, event-time bindings, guard facts and invalidation | Passive-call and DMLS tests pass, including an invalid nested call in an unreachable branch and `set` invalidation. | L1 |
| Shell approval, frozen bytes, late-read refusal and mapping-only option guidance | Shared preflight/executor and both hosts' CLI tests pass; exact positions and structured cause remain intact. | L1 |
| Child state, schema isolation, source-relative files, mutation boundary | Claudine invocation cases pass for `prep`, `proxy`, inline/referenced groups, isolation, and writes outside the allowed root. | L1 |
| Passive initializer writes, including computed targets | Nine dedicated public dry-run invocation cases pass and assert no writes. | L1 |
| Error classification, handling, and authored positions | Every previous required instance is accounted for above; registered code/detail validation and handler tests pass. | L1 |
| Passive verb/signature completion, expression completion inside arguments, unfinished scalars | DMLS provider and registered-host protocol tests pass; completion/validation cases run no action. | L1 |
| Every displayed capability overload has a runnable example | Capability tests parse, check, and bind every row to its stated overload without executing effects; separate shell example is approved as exact bytes. | L1 |

These requirements concern grammar, preparation, execution, and diagnostic
data. They add no keyboard encoding, focus, terminal-color, scrolling, or
other terminal-emulator requirement needing L2 or L3 evidence.

The independent snapshot check started with `a: 0`. Under `initialize`,
`set('a', 1)` followed by `set('b', a)` made the composed body print `1/1`.
One mapping, `set: {a: 1, b: "{{ a }}"}`, printed `1/0`. Both exited 0.
This matches the shared executor's pre-write snapshot rule and the guides.

The following canonical slices ran on Linux:

| Area | Filter | Result |
| --- | --- | --- |
| Darkmatter | `test(/lifecycle_call_form/)` or `test(/^lifecycle::executor::tests::call_form::/)` | 109 passed |
| Claudine | `test(/lifecycle_call_form/)` | 125 passed |
| Darkmatter | `test(/^diagnostic_excerpts::/)` or `test(/^diagnostics::frontmatter::/)` | 89 passed |
| Claudine | `test(/^dry_run_initialized_files::lifecycle_call_form/)` | 9 passed |

That is 332 passing test executions; the filters overlap. No selected test
reached 5 seconds. Both `just check-tier-coverage` checks report zero stranded
tests. The integration modules are included by their declared consolidated
targets, and the focused runs confirm they compile and are selected by L1.

Independent CLI probes used temporary directories, isolated configuration,
and a local provider stub. They confirmed direct/inline expression codes,
plain/multiline late-read columns, a transcluded child's operand position,
and all three classified JSON schema-validation rows. Every invalid probe
exited 1 and launched no provider. Inline/referenced group probes retained
the outer and nested expression codes. Transcluded-child call/mapping controls
both succeeded with the local provider stub and did not execute child events.
The two snapshot controls exited 0.

Full package and lint gates were already recorded by repair. This review
changed only review/implementation records, so it did not repeat full package
runs, lint, remote runs, or formatting. Cross-OS evidence remains CI's concern
for the readiness decision.

### Input robustness

The shared stack validators' public schema/preparation tests were rerun.
The default for invalid stack shapes is a located refusal before the stack
runs. The defined exceptions remain: omitted/null ordinary events and empty
root collections mean no actions; `cancelled: null`, empty explicit branches,
and null/empty-object loop gates retain their separate refusals. Root scalar
calls, malformed strings, whole-field numbers, mixed/all-invalid lists, empty
strings, and the other fields' wiring controls are covered in those matrices.

This fix adds expression grammar inside decoded YAML scalars, not a new
document loader. The existing YAML loader is exercised through plain,
quoted, escaped, block, and multiline values; it does not need a duplicated
document-shape matrix for call expressions. The scan for `serde(default)`,
filtered elements, `unwrap_or_default()`, and swallowed parses found no new
load-bearing parse that silently produces an empty action or admits an
invalid call. The inspected defaults concern omitted `with` overlays;
signature projection filters only already-selected parameters, and scalar
projection's `.ok()` selects a diagnostic span after parsing already failed.

### Reported slow tests

Earlier slow-test evidence is retained below. Focused passing runs do not
establish that package-run contention disappeared. No new speed attempt was
made during this review, and the prior recorded investigation is not reopened
as a missing-attempt finding.

| Previously reported test/group | OS and measurements | Recorded attempts and current evidence |
| --- | --- | --- |
| `dry_run_initialized_files::lifecycle_call_form_a_referenced_prompts_inclusion_of_a_call_initialized_file_is_not_checked::unrelated` | Linux: 3.86 s alone, 5.21 s in the earlier package run; this review's nine-test slice: 4.029 s | Phase 2's shared dry-run investigation is recorded as attempt 1: schema-string checks were negligible, prior-tree timings were comparable, and sampling identified schema default-plan compilation. No speed change or second attempt; accepted in review 1. No fresh package measurement here. |
| DMLS `claudine_task_guards::{task_guards_check_pid_arguments_and_group_when_stays_unknown,task_guards_leave_data_when_untyped,task_guards_nested_lifecycle}`; `registered_error_codes::container_events::reads::{task_file,inline_group,catalog_file}`; `lifecycle_host_profile::resume_pacing::{a_malformed_resume_delay_is_flagged_at_its_delay_key,resume_completes_delay_backoff_and_backoff_values}` | Linux: earlier alone subgroup 3.7–4.8 s; package 5.0–5.9 s, with an earlier 5.96 s guard case. Final repair reports five of these at 5.3–5.7 s without identifying which five. | Existing startup contention, no speed change. Exact per-test alone figures and the final five names are not fully retained; this is a reporting limit. These tests were not modified by this fix. |
| Other Claudine CLI dry-run groups, especially `dry_run_task_turn_writes`, `dry_run_body_mode`, `dry_run_later_state`, and `dry_run_initialized_files` | Linux: 248 slow tests in the repair's package run, 154 counted in the task-turn group. Earlier Phase 5 recorded 239 other tests at or above 5 s. | Shared investigation as above; individual names and before/after figures are not fully retained. No new attempt or package remeasurement in this review. |
| Earlier combined motivating-initializer invocation test and two sequence invocation cases | macOS: combined test 5.4 s; Linux: sequence cases initially 5.3/6.0 s | Recorded change split process-heavy checks into smaller tests; later Linux measurements 0.8–3.8 s. This review's invocation slice has no test at or above 5 s. |
| Claudine CLI remote package runs | Windows: 1,914 slow tests; WSL2: 2,045 | Repair records the known process-spawn cost but not individual names/timings. No new claim of speed improvement or missing-attempt finding. |

## Implementation record correction

Corrected the implementation log's statements that direct and inline
composition still replace catalog/nested operand errors with schema errors.
A dated note records the repaired behavior, focused tests, independent
commands, and the absence of provider launches. The first review's earlier
reproduction remains explicitly historical. This correction is not a finding
or an item for human review.

The previous review now links to this review. Its `implemented` and
`implemented-by` claims are unchanged. The specification was not edited.
