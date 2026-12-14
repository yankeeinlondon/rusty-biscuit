---
$schema: feature-review.yaml
ready: false
findings:
  - id: R3-F1
    priority: high
    description: Dry runs report a certain completion error for a handoff an earlier conditional stop may bypass
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-14T11:16:48-08:00
spec: 2026-12-05-compose-prompts-only-for-eager-required/spec.md
implemented: true
description: A **fix** review of `2026-12-05-compose-prompts-only-for-eager-required/spec.md`
fix: 2026-12-05-compose-prompts-only-for-eager-required/review-3.md
previous: 2026-12-05-compose-prompts-only-for-eager-required/review-2.md
next: 2026-12-05-compose-prompts-only-for-eager-required/review-4.md
implemented-by: claude/opus
repaired-on: "2026-12-14T11:27:06-08:00"
---

# Review 3

The fix is **not production ready**. Both previous findings' required instances are repaired. One additional reachability case remains: a dry run reports a certain completion error for a call that a conditional `stop` may prevent. A live invocation of the same document succeeds. The repair can use the existing reachability information; no new execution model or author decision is needed.

## Previous Finding Verification

Read review-2.md and its repair ledger before investigating new cases, and checked review-1.md for earlier open findings and human rulings. There are no human rulings or still-open earlier findings. The previous ledger enumerates **26 child rows for R2-F1 and 22 for R2-F2**, including late additions; those rows, rather than its stated inventory total, define the verification scope.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — Sequence proof refuses completion checks that initialization or an earlier stop bypasses | R2-F1.1–R2-F1.26 | **verified fixed** | Checked every child through the tests and invariants enumerated below. Literal-true conditional stops remove the later calls; initialization skip/proxy removes the abandoned prompt's findings; uncertain initialization bypasses downgrade findings; a live root whose initialization fell through retains its decisive refusal. | None of the required instances. R3-F1 is a newly found sibling: a nonliteral conditional stop weakens the barrier but its handoff finding is not downgraded for reporting. |
| R2-F2 — Sequence prompt checks judge stale values from before initialization writes | R2-F2.1–R2-F2.22 | **verified fixed** | Own-file initialization rewrites become pending in future occurrences and dry runs. Explicit task validation and composition defer their verdict to the stabilized reread. The fake provider receives `Summary: ready note=given`, initialization runs once, and completion succeeds. Eager and launch-control controls pass. | None. The post-initialization include behavior is consistent with the spec's read order. |

The five review-1 findings were already closed by review-2. Their union-selection, shell-writer, placeholder-origin, declaration-location, and nested-body/root-reference controls pass again in this review's retained slices. The new finding does not reopen those repaired reproductions.

### Required-instance evidence

Every child row in the previous ledger is included below. An invariant is a production restriction that rules the defect out at that site, rather than agreement between two paths.

| Required child rows | Checked evidence |
| --- | --- |
| R2-F1.1–R2-F1.6 | Library `required_property_{root_start,container_entry,prompt_entry,chained}_prep_after_a_stop_is_unreachable` tests, plus the live root stopped-prep test. Both nested/prompt entry events are exercised. These use the specified literal-true conditional stop. |
| R2-F1.7 | Library own-initializer skip/proxy and possible-skip tests; CLI `required_property_sequence_prompt_whose_initialize_{skips,proxies}_runs`. The source is abandoned before admission. |
| R2-F1.8–R2-F1.12 | `required_property_handoff_target_whose_initialize_leaves_is_not_refused` checks root prep/proxy, nested entry, prompt entry, and chain-tail targets for both skip and proxy. `Walk::handoff_target` combines target initialization reachability with the incoming route. |
| R2-F1.13 | Retained dry-run stopped-prep and skipping-target tests report no completion error. |
| R2-F1.14–R2-F1.16 | Live guard, skip, proxy, stopped-prep, masked-body, enclosing-control, and group controls pass. Shared Darkmatter event traversal terminates an event at stop. Body analysis installs an empty lifecycle; root live initialization precedes the barrier. |
| R2-F1.17 | `required_property_group_leg_whose_initialize_leaves_is_not_decisive`: skip removes findings; possible skip produces warnings. Group legs enter the ordinary prompt constructor. |
| R2-F1.18 | `Walk::prompt` and `Walk::handoff_target` pass their initialization route into `OccurrenceFacts`; `Never` returns no findings and `Maybe` downgrades certainty. The preceding tests exercise both constructors. |
| R2-F1.19 | `required_property_prompt_start_prep_after_its_own_initialize_skip_is_unreachable`, plus dry-run stopped-call controls: a certainly unreachable call produces no handoff row. The additional possibly reachable shape is R3-F1. |
| R2-F1.20–R2-F1.22 | Retained dry-run tests cover explicit tasks whose initialization skips, direct compose whose initialization skips/proxies, and a root initialization skip. Checked `completion_rows`, `previewed_completion`, and `attach_completion` route handling. |
| R2-F1.23–R2-F1.24 | `has_entry_handoff` only enables the checked walk; it cannot itself refuse. `controls`/`nodes_control` preserve stop's event-local meaning; container controls conservatively prevent decisive refusal. Task setup/teardown remain rejected grammar. |
| R2-F1.25 | Live admission runs after `run_initialize_stages` and the stabilized preparation. The real sequence skip/proxy tests verify the ordering without provider network access. |
| R2-F1.26 | `required_property_live_root_initialize_guard_that_fell_through_still_refuses` passes. Both live barrier constructors supply `root_initialize_ran: true`; dry-run requests keep it false. |
| R2-F2.1–R2-F2.6 | `required_property_prompt_whose_initialize_rewrites_it_is_pending` checks explicit prompt, root prep/proxy, nested prep, prompt prep, and chain-tail placement. The unknown-key rewrite control also passes. |
| R2-F2.7 | Unguarded and guarded fake-provider self-rewrite tests assert the file write, exact delivered prompt with caller `note`, one launch, one initialization event, and root success. |
| R2-F2.8 | `required_property_dry_run_initialize_rewrite_of_its_own_file_is_no_error` covers ordinary task and handoff projections. |
| R2-F2.9–R2-F2.12 | Direct/adopted prompts retain staged preparation; live admission consumes materialized post-initialization values. Plain initialization `set`, other-file rewrite, root/body/enclosing-writer, and passive-reader controls pass. `InvocationKnowledge::Run` still consumes settled initialization state. |
| R2-F2.13–R2-F2.14 | `root_body`/`nested_body` install masked events; enclosing initialization is already in container reach. Nested input discovery still declares its container's initialization writes. These paths do not acquire a second prompt-owned initialization. |
| R2-F2.15 | Dry-run eager known-key and unknown-key self-rewrite tests pass. `own_rewrites` supplies keys to inputs/preview, and unknown-key rewrites defer judgment through `rewrites_unknown_keys`. |
| R2-F2.16 | The retained hint-rewrite test confirms that both live and dry-run invocation refuse a wrong-typed launch-selection hint before initialization. This is an earlier input use, not completion admission. |
| R2-F2.17 | `validate` retains the request's document epoch and prepared context; `run` consumes both. Caller-input agreement, JIT, and source-format controls pass after the staging change. |
| R2-F2.18–R2-F2.19 | Body composition remains on the masked-event path in `iterate.rs`. The root validation probe remains after root initialization with its input layers. JIT and body/source-format controls pass. |
| R2-F2.20 | `required_property_sequence_eager_value_its_own_initialize_writes_runs` passes and checks the delivered initialized value and one launch. |
| R2-F2.21 | `dry_run_launch_values::task_timeout` passes, including `its_own_initialize_deleting_the_timeout_keeps_the_conflict`. `own_rewritten` affects schema/composition inputs, while launch controls retain their earlier read. |
| R2-F2.22 | `sequence_initialize_include_preflight::existing_include::a_sequence_whose_include_exists_runs_unchanged` passes: the appended marker is delivered and initialization runs once. Missing-include static-preflight controls remain refused before any action. |

## Unblocked Findings

### R3-F1 — Dry runs report a certain completion error for a handoff an earlier conditional stop may bypass

**Priority: high. Authority: spec**, “When a branch, value, or target is unresolved, carry that uncertainty forward,” and “Use the same analysis in `claudine … --dry-run`,” with errors reserved for proven failure and warnings for uncertainty. A normal document using `when: "fm.go == true"` reaches this defect. It is a newly found sibling of review-2.md's R2-F1, not a regression of its literal-true stopped-call cases.

**Defect class:** call reachability is recorded for the live refusal decision but lost before the same call's completion certainty is reported.

In the Claudine library, [Walk::handoffs_in](claudine/lib/src/composition/sequence/preflight/completion.rs:615) receives `handoff.reach == RouteReach::Maybe` after a nonliteral conditional stop. It weakens only `Reach.guaranteed`, retaining `route: here.route`. `OccurrenceFacts::analyze` downgrades findings only for an unknown writer or a `Maybe` route, so this target retains `severity: error` and `certainty: certain`. The barrier correctly leaves it to its turn because `decisive` is false. In the Claudine CLI, [handoff_rows](claudine/cli/src/commands/document_check/inputs.rs:319) publishes that finding unchanged for both root and task subjects.

Save this as `seq.yaml`, alongside `plain.md` containing `Plain.` and the `needs.md` below:

```yaml
kind: sequence
agent: goose
go: true
start:
  - when: "fm.go == true"
    then: [stop]
  - prep: ./needs.md
sequence:
  - name: plain
    prompt: ./plain.md
```

```markdown
---
$schema:
  summary: string(required)
---
Summary.
```

With the fixture's compiled fake Goose provider, `claudine sequence seq.yaml` succeeds, launches only `plain.md`, and never calls `needs.md`. `claudine sequence seq.yaml --dry-run --json` exits **2** with an `output/required-property` error for `summary`, `problem: missing`, `certainty: certain`. Since this passive walk deliberately does not evaluate the guard, it should preserve a **possible warning**, exit **1**. Resolving the guard through a new evaluator is unnecessary.

The sweep copied the existing required-property CLI fixture and varied only call placement, event, or call verb. Both `prep` and `proxy` were run at every failing placement below. Each dry run produced exactly one completion error; controls establish that the missing requirement and conditional stop are load-bearing.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Root `start` call | Conditional stop, then prep/proxy | Both exit 2, `missing/certain` error | Possible warning, exit 1 |
| R3-F1.2 | Referenced nested sequence `initialize` call | Same stop and both call verbs in the sequence document | Same error | Possible warning |
| R3-F1.3 | Referenced nested sequence `start` call | Same | Same error | Possible warning |
| R3-F1.4 | Explicit prompt task `initialize` call | Same stop and both verbs in the prompt document | Same error | Possible warning |
| R3-F1.5 | Explicit prompt task `start` call | Same | Same error | Possible warning |
| R3-F1.6 | Chained target `initialize` call | Root proxies to caller; caller conditionally stops before prep/proxy | Same error for final target | Possible warning through the chain |
| R3-F1.7 | Chained target `start` call | Same | Same error for final target | Possible warning through the chain |
| R3-F1.8 | Group-leg prompt's `initialize` call | Prompt leg conditionally stops before prep/proxy | Same error | Possible warning |
| R3-F1.9 | Group-leg prompt's `start` call | Same | Same error | Possible warning |
| R3-F1.10 | Root handoff reporting consumer | R3-F1.1 through `root_handoffs` and `handoff_rows` | Publishes the error unchanged | Preserve call uncertainty in the published detail and severity |
| R3-F1.11 | Task/chain handoff reporting consumer | R3-F1.2–R3-F1.9 through `CheckedTask::handoffs` | Publishes the error unchanged | Same reporting rule for every subject |
| R3-F1.12 | Live sequence barrier and event execution | Root fixture above | **Clean:** succeeds, exactly one plain-prompt launch; later call is nondecisive | Retain this behavior |
| R3-F1.13 | Certainly stopped call control | Replace the guard with literal `"true"` | **Clean:** exit 0, no completion row | Retain unreachable-call omission |
| R3-F1.14 | Certainly reached call controls | Replace guard with literal `"false"`, or remove the conditional | **Clean:** exit 2, one completion error | Retain certain failure when the call is reached |
| R3-F1.15 | Ordinary prompt/direct completion consumers | Own initialization may skip; body hooks masked | **Clean:** retained possible-initialization tests downgrade; masked bodies have no own event | Preserve those route facts; do not downgrade every nondecisive task indiscriminately |
| R3-F1.16 | Excluded call inventories and enabling gate | Guarded/tolerated calls, group-container events, direct single-document target preview; `has_entry_handoff` | **Clean by contract:** these targets are not followed; the gate only enables analysis. Retained guarded-entry test reports no row | Preserve the existing bounded inventory; do not expand it |

**Recommended repair:** carry each followed call's `handoff.reach` into its completion route, combining it with the incoming route, so the existing `OccurrenceFacts::analyze` downgrade and chain propagation apply. Keep `decisive` separate: a task can be nondecisive for reasons other than uncertain reachability. Add public checked-sequence assertions for the listed placements and a representative CLI JSON regression checking the warning's typed detail and exit code. Reuse the existing schema and reachability machinery; no new syntax, file reads, or general control-flow simulator is warranted.

## Blocked Findings

None. R3-F1 has a small repair within the spec and existing decisions. No human-in-the-loop item is needed.

## Recurrence

R3-F1 repeats **review-2.md, R2-F1 — Sequence proof refuses completion checks that initialization or an earlier stop bypasses**. It is a **sibling the earlier sweep missed**. The repair fixed literal-true stopped calls, initialized-away targets, and the barrier's decision for a possible call. Its `required_property_root_start_prep_after_a_stop_is_unreachable` test also checks a nonliteral guard, but asserts only that the call is nondecisive; it does not check the finding's certainty or the dry-run result for that shape.

That sweep needed to follow `Handoff.reach` through `Reach`, `OccurrenceFacts::analyze`, and both root/task branches of `handoff_rows`. The current sweep includes those consumers, both call verbs, both applicable entry events, recursive chains, and group-leg prompts. The required boundary remains the existing three-state reachability summary. This finding requires no broader execution modeling.

## Verification and coverage

Used the Claudine, Rust, Rust testing, and Just skills. Read the specification, both earlier reviews and repair ledgers, implementation record, changed production paths and tests, and the affected topic/caller-skill documentation. No agents were delegated. All execution was non-interactive and hermetic; no provider network call, terminal window, or browser window was used.

| User-facing requirement | Strongest reviewed evidence and appropriate level |
| --- | --- |
| Both modes collect only required eager inputs and validate supplied values | L1 public preparation and both eager-only PTY collection tests. No new keyboard-encoder behavior is promised. |
| Defaults, generated exemptions, nested constraints, lower schema layers, raw JSON Schema | L1 `prompt_launch_contract`, shared launch/placeholder tests, and retained completion controls. |
| Winning document placeholders differ from caller nulls | L1 origin classifier, public composition, sequence compose/inline, caller-input agreement, and nullable-arm regressions. |
| Compose before start, then judge live completion; inline also sees accepted edits | L1 fake-provider runtime tests assert delivered fallback, later values, completion failures, and error routing. |
| Early refusal respects action order, bypasses, recovery, and actual reads | L1 shared analysis, public sequence checking, and fake-provider tests pass for previous instances. Dry-run uncertainty has the R3-F1 gap. |
| Sequence barrier precedes the first task; later inputs/guards, groups, body masking, and references agree | L1 public checked graphs, zero-launch refusal controls, JIT/source-format and caller-input agreement cases. |
| Prompt initialization rewrites precede launch verdict and delivered body | L1 guarded/unguarded/eager self-rewrites assert exact prompt, persisted value, event count, launch count, and completion. Existing-include and missing-include controls pass. |
| Inline exact-name warning suppression still enforces completion | L1 shared token tests, fake-provider runtime, `md`, and published-host DMLS tests. |
| Dry-run exit grades, deduplication, code/detail, authored locations | L1 CLI JSON/stderr tests pass for prior cases; R3-F1 covers the additional false error. |
| `md schema validate` run view, `--composed`, and ordinary-document behavior | L1 real CLI tests, including output-contract conformance and referenced declarations. |
| DMLS prompt recognition, locations, code completion, and detail validation | L1 unpresented LSP sessions against published-host fixtures. |
| Prompt migration and PR commit/abort/unattended behavior | Read shipped declarations and report creation ordering; all three frozen PR behavior tests pass at L1 without staging or committing repository changes. |

L1 is appropriate for these schema, document, and execution contracts. The spec introduces no physical-key, terminal-emulator rendering, or browser requirement needing L2/L3. The reviewed modules are compiled by declared targets; fixture seams use the canonical `test-fixtures` feature. `just check-tier-coverage claudine darkmatter` reports zero stranded tests.

Runs performed on Linux in this review:

- Claudine `just test-slice 'test(/^required_property/) | test(/required_property_tests::/) | test(/^prompt_launch_contract/)'`: **138 passed**, one slow test listed below.
- Darkmatter `just test-slice 'test(/^prompt_completion/) | test(/^prompt_launch/) | test(/required_property/) | test(/^lifecycle_created_files/)'`: **153 passed**, none slow.
- Claudine retained initializer/include, JIT, source-format, timeout, frozen PR, placeholder-origin, caller-input agreement, and eager-only PTY slice: **60 passed**, six slow tests listed below.
- Temporary bounded observation sweep: **22 passed**, none slow after separating the live run from the dry-run observations. Eighteen dry-run cases establish the incorrect current result, three controls establish expected behavior, and one live case establishes success despite the dry-run error. Passing an observation assertion does not make the observed behavior correct.

Two initial nested live probes incorrectly placed `go` on the task row instead of the nested document; those setup cases were corrected to referenced sequence documents before interpreting the sweep. No production change was made. Temporary probe code was removed, retaining the existing implementation and tests. Full-suite, lint, and cross-OS results in the previous repair are historical evidence; this review did not repeat them. Cross-OS proof does not affect readiness here.

### Input robustness matrix applicability

This work changes semantic schema projection, lifecycle analysis, initialization staging, and diagnostic consumers over existing parsed documents. It adds no configuration loader or deserializer, so the configuration-reader robustness matrix does not apply. Reviewed the changed analysis paths for defaulted parse failures, optional-field conflation, string filtering, and discarded errors. Their passive-analysis fallbacks retain separate grammar/schema validation; no additional configuration-reader finding was established.

### Reported slow tests

No new slow-test finding is raised. The retained threshold crossings below belong to the already reported sequence/dry-run group. The implementation record describes two investigations: locating default-plan compilation cost and checking an apparent duplicate compilation, which proved to be a different schema. No third optimization attempt or full-package timing rerun was made here. Missing individual historical figures are identified rather than inferred.

| Test / group | OS | Before / historical evidence | This review / after | Attempts and limits |
| --- | --- | --- | --- | --- |
| `required_property_dry_run::required_property_dry_run_task_initialize_set_matches_the_live_refusal` | Linux | Alone 4.2–4.4 s; package 5.1 s | **5.069 s** in the 138-test slice | Existing shared-cause investigations; no new alone/package pair. |
| `dry_run_launch_values::task_timeout::literal_step_timeout` | Linux | Existing dry-run group; individual before-time not recorded | **5.005 s** in the 60-test slice | Same shared cause; no separate optimization or alone measurement. |
| `dry_run_launch_values::task_timeout::absent_timeout_launches` | Linux | Same; individual before-time not recorded | **5.418 s** in the slice | Same. |
| `dry_run_launch_values::task_timeout::defaulted_timeout` | Linux | Same; individual before-time not recorded | **5.444 s** in the slice | Same. |
| `sequence_child_inputs_agreement::a_dry_run_fires_no_lifecycle_event` | Linux | Existing sequence/dry-run group; individual before-time not recorded | **5.386 s** in the slice | Same. |
| `sequence_child_inputs_agreement::a_later_valid_write_reaches_the_document_over_the_authored_value` | Linux | Earlier package group 5.0–5.7 s; review-2 slice 5.057 s | **5.414 s** in the slice | Same; no new alone/package pair. |
| `sequence_child_inputs_agreement::an_inherited_target_resolves_beside_the_sequence` | Linux | Existing sequence/dry-run group; individual before-time not recorded | **5.434 s** in the slice | Same. |
| `dry_run_launch_values::task_timeout::{its_own_initialize_deleting_the_timeout_keeps_the_conflict, interpolated_timeout}` | Linux | Previous repair package 5.15 / 5.73 s; focused approximately 4.4 s | **4.648 / 4.591 s** in this slice | Previously reported; no new speed claim. |
| Temporary `required_property_dry_run::review3_{chain_start,root,prompt_start}_conditional_stop` combined probes | Linux | Initial combined dry/live cases **5.069 / 5.087 / 5.113 s** in a six-test slice | Split observations **1.984 / 1.997 / 1.936 s**, live root **2.529 s**; final sweep maximum **2.722 s** | One change: separate the dry report from the representative live control. All observations retained; temporary probes then removed. No package/alone timing pair needed for removed probes. |
| Previously split required-property runtime/dry-run cases | Linux / Windows | Review-2 reports declaration refusal predecessor 5.45 s on Linux; Windows union/reference 6.8 s, entry-prep 8.8 s, union-transition 5.26 s | Reported successors 0.9–1.2 s on Linux, 4.0–4.4 s for Windows entry-prep, 2.5/2.7 s for Windows transition | Recorded split attempts retained; no Windows measurements here. |
| `required_property_dry_run::required_property_dry_run_earlier_shell_task_is_no_certain_error` | Windows | Earlier package 7.9 s / focused 4.2 s | No Windows remeasurement | Previously reported; not a new finding. |
| Existing Claudine default-plan and Darkmatter LSP startup groups | Linux and other OSes | Implementation log reports Claudine examples 8.5 s alone / 10.2 s package and 7.2 / 9.7 s; LSP group 4.0–4.5 s alone / 5.1–5.8 s package. Previous repair reports 484 Claudine and six Darkmatter slow tests | No full-package rerun; Darkmatter focused slice has none slow | Historical group report retained; per-test gaps remain historical record limitations. Cross-OS slow groups were not measured here. |

## Implementation record correction

Corrected two current descriptions in `implementation-log.md`: the barrier gate also considers body occurrences and entry handoffs, and the previous claim that explicit tasks still judge their own initialization rewrite from stale state is no longer true after the review-2 repair. A dated note records the source inspection, passing rewrite controls, and the distinct dry-run reporting defect found here. Historical test results and dated earlier-review observations remain unchanged. These factual corrections are not findings or human-review items. The specification was not edited.

## Decisions checked

The review-2 repair's post-initialization prompt reread follows the spec's “initialize and stabilized read → Validate launch inputs → Compose prompt” order. The existing-include regression verifies the resulting delivered text; static missing-include preflight remains unchanged. Keeping that behavior is the recommendation already supplied by the spec, so it does not warrant another author interruption. No item meets the human-in-the-loop or post-cycle human-review test.

## Repair

> **started at:** 2026-12-14T11:27:06-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Dry runs report a certain completion error for a handoff an earlier conditional stop may bypass. **Class:** a fact that a point of a route is only possibly reached is folded into the barrier's decisiveness (`Reach.guaranteed`) but not into the route reachability (`Reach.route`) that grades a finding's certainty. Sweep: `grep -n "guaranteed\|route:" completion.rs` lists every `Reach` construction or weakening (11 sites); each is a row below. | fixed | All 18 child rows are fixed or clean. The production change is two `Reach.route` folds in `claudine/lib/src/composition/sequence/preflight/completion.rs`: `handoffs_in` folds in the call's own reach, and `handoff`'s `after_reach` folds in an unprepared target schema. `Reach.decisive` is unchanged. Docs updated: `claudine/docs/topics/flow-control/sequences.md` and the caller skill `use-claudine/sequences.md`, republished with `just publish-skills`. Sweep, subagents, and repairs were done inline: the class is one 1,200-line module, the scan was mechanical, and the repair was two lines. |
| R3-F1.1 | Root `start` call (prep and proxy) after a conditional stop → possible warning, exit 1 | fixed | `Walk::handoffs_in` now sets `route: here.route.min(handoff.reach)`, so `OccurrenceFacts::analyze` downgrades the target. `composition::sequence::preflight::required_property_tests::required_property_root_start_call_after_a_possible_stop_is_possible` covers prep and proxy, both live and dry-run projections: `(summary, Warning, Possible)`, nondecisive, no refusal. It fails on the reverted code. |
| R3-F1.2 | Referenced nested sequence `initialize` call → possible warning | fixed | `composition::sequence::preflight::required_property_tests::required_property_nested_sequence_entry_call_after_a_possible_stop_is_possible` covers `initialize`, prep/proxy, and a referenced `inner.yaml` (plus the inline form). Fails on the reverted code. |
| R3-F1.3 | Referenced nested sequence `start` call → possible warning | fixed | Same test, `start` event, both verbs, referenced and inline. |
| R3-F1.4 | Explicit prompt task `initialize` call → possible warning | fixed | `composition::sequence::preflight::required_property_tests::required_property_prompt_entry_call_after_a_possible_stop_is_possible` covers `initialize` with both verbs on an explicit prompt task. Fails on the reverted code. |
| R3-F1.5 | Explicit prompt task `start` call → possible warning | fixed | Same test, `start` event, both verbs. |
| R3-F1.6 | Chained target `initialize` call → possible warning through the chain | fixed | `composition::sequence::preflight::required_property_tests::required_property_chained_call_after_a_possible_stop_is_possible`: the root container preps `link.md`, whose `initialize` possibly stops before prep/proxy of `needs.md`. The final target is a possible warning and the link has no finding. The route propagates through `Self::handoff` because `before`/`after` receive the downgraded `reach`. Fails on the reverted code. |
| R3-F1.7 | Chained target `start` call → possible warning through the chain | fixed | Same test, link `start` event, both verbs. |
| R3-F1.8 | Group-leg prompt `initialize` call → possible warning | fixed | `composition::sequence::preflight::required_property_tests::required_property_group_leg_entry_call_after_a_possible_stop_is_possible`: the group-leg prompt's `initialize` with both verbs. Fails on the reverted code. |
| R3-F1.9 | Group-leg prompt `start` call → possible warning | fixed | Same test, `start` event, both verbs. |
| R3-F1.10 | Root consumer `root_handoffs` → `handoff_rows` publishes the downgraded warning | fixed | `handoff_rows` publishes findings unchanged, so it publishes the corrected grade without a code change. CLI `required_property_dry_run::required_property_dry_run_root_{prep,proxy}_after_a_possible_stop_is_a_warning` use the review's root fixture, one test per verb: exactly one row, `severity: warn`, detail `(summary, missing, possible)` at `needs.md`, and exit 1. On the reverted code it exits 2, reproducing the review. |
| R3-F1.11 | Task/chain consumer `CheckedTask::handoffs` → `handoff_rows` publishes the downgraded warning | fixed | CLI `required_property_dry_run_task_call_after_a_possible_stop_is_a_warning`: a prompt task's `start` possibly stops before prep. One warning row with the same typed detail under task `first`, and exit 1. On the reverted code it exits 2. The task, chain, and group subjects share the `CheckedTask::handoffs` branch, which the library tests above cover. |
| R3-F1.12 | Live barrier and event execution stay clean (later call nondecisive, run succeeds) | clean | The barrier still refuses only `decisive` errors (`completion_refusal`). The handoff stays nondecisive because `guaranteed` still folds in `handoff.reach`. Each new library test asserts `refused_property == None` under the live projection (`check_files`, root `initialize` already run). Event execution code is unchanged. |
| R3-F1.13 | Literal-true stopped call still omitted | clean | `composition::sequence::preflight::required_property_tests::required_property_certainly_reached_or_stopped_call_keeps_its_grade`: with `when: "true"`, `root_handoffs` has no graded finding. The existing `composition::sequence::preflight::required_property_tests::required_property_root_start_prep_after_a_stop_is_unreachable` and `required_property_dry_run_root_prep_after_a_stop_is_no_error` still pass. |
| R3-F1.14 | Literal-false / unguarded call still a certain error, exit 2 | clean | The same control with `when: "false"` keeps `[certain()]`. The existing unguarded `required_property_dry_run_entry_prep_target_is_judged` (exit 2, certain error) and the `*_is_refused_before_any_task` tests still pass. |
| R3-F1.15 | Ordinary prompt/direct completion consumers keep their own route facts; no indiscriminate downgrade | clean | Only handoff routes changed. `Walk::prompt`, the body occurrences, `previewed_completion`, and `completion_rows` keep their own route facts. The retained possible-initialization tests (`composition::sequence::preflight::required_property_tests::required_property_prompt_whose_initialize_may_leave_is_possible`, `..._group_leg_whose_initialize_leaves_is_not_decisive`) still pass, and `composition::sequence::preflight::required_property_tests::required_property_guarded_task_keeps_its_finding_but_is_not_decisive` still keeps a certain finding. |
| R3-F1.16 | Excluded call inventories and `has_entry_handoff` gate unchanged | clean | `entry_handoffs` is unchanged, so the inventory and the `has_entry_handoff` gate are unchanged. `required_property_guarded_or_tolerated_handoff_is_not_followed` and `required_property_dry_run_guarded_entry_prep_target_is_no_error` still pass. |
| R3-F1.17 | Sweep site: task `when:` / checked-item `when:` / container loop weaken only `guaranteed` (`Walk::step`, `Walk::task`, nested sequence) | clean | Contract: a task's own `when:`, a checked item's `when:`, or a loop decides whether that task runs at all. Its finding is reported under that task's own subject, as "fails when selected", which matches the admission check at its turn. The existing `composition::sequence::preflight::required_property_tests::required_property_guarded_task_keeps_its_finding_but_is_not_decisive` encodes that, and review row R3-F1.15 forbids downgrading every nondecisive task. A handoff behind an undecidable stop differs: a guarded call is not followed at all, so a possibly-stopped call is its nearest analog, and it is graded possible. |
| R3-F1.18 | Sweep site: chained target's `start` calls after a target whose schema the walk could not prepare (`after_reach` weakens only `guaranteed` via `passes`) | fixed | Found by the class sweep, before the inventory closed. `after_reach` weakened only `guaranteed` when the target's schema could not be prepared, so a launch refusal could skip the target's `start` calls while their findings stayed certain. The route is now `Maybe` when `completion.is_none() && declares_schema`. A completion finding of the target fails only after `start`, so it keeps the existing route. `composition::sequence::preflight::required_property_tests::required_property_call_after_a_target_with_an_unprepared_schema_is_possible` gives a possible warning and fails when only this change is reverted. Decision: grade it possible rather than certain. The other option, omitting the row, would lose a finding when the run's own schema loader succeeds after all. |

> **inventory complete:** 19 rows

### Outcome

**Complete.** Elapsed about 37 minutes (11:27–12:04).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Of the 18 child rows, 11 are fixed (including the sweep-found R3-F1.18) and 7 are clean. No findings remain open.

Verification on Linux:

- `just test-slice 'test(/preflight::required_property_tests::/)'` passed 61 of 61. Each new placement test fails with the route fold reverted.
- `just test-slice 'test(/^required_property_dry_run::/)'` passed 30 of 30. The new CLI tests exit 2 on the reverted code and exit 1 with the fix.
- `just test` (claudine) passed 18,167 of 18,167 (16 skipped). It recorded 454 slow tests, all in the already reported sequence, dry-run, and shell-approval groups; none of the new tests is slow. An earlier run had 6 `completion_delayed::*` failures: `target/debug/claudine` was rebuilt without `test-fixtures` while `just lint` ran concurrently. All 6 passed alone, and the clean rerun passed.
- `just lint` (claudine): exit 0, no warnings.
- `just check-tier-coverage claudine`: 0 stranded tests.

Cross-OS check: not required. No path, file-system, process, terminal-output, or `cfg` code changed, and the compared diagnostics carry no path or line-ending change. The blast radius is claudine, claudine-cli, and claudine-contract (3 packages).

Slow tests: no new test reached 5 s. The root CLI regression took 4.57 s in the package run as one two-spawn test. Splitting it into one test per verb (one attempt) brought each to 2.0–2.3 s. The existing slow groups were reported by earlier cycles; no new attempt was made on them.
