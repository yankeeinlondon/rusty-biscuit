---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-09T05:57:09-08:00"
spec: 2026-12-06-one-state-passing-rule/spec.md
implemented: false
description: "A **fix** review of `2026-12-06-one-state-passing-rule/spec.md`"
fix: 2026-12-06-one-state-passing-rule/review-4.md
previous: 2026-12-06-one-state-passing-rule/review-3.md
---

# Review 4: One state passing rule

The fix is **production ready** under the specification's acceptance criteria. R3-F1 is verified fixed across all 29 required instances, including the three rows added by the repair's sweep. No new finding remains, and no author decision is needed.

## Previous Finding Verification

Read reviews 1–3 and their repair ledgers before assessing the current implementation. None contains a human ruling or a blocked finding. Review 3 had closed every earlier finding; R3-F1 was the only open parent finding entering this review. The table below records that history as well as the current verification. The detailed inventory following it checks every child row of review 3's repair ledger; its disposition labels were not accepted as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Root reference execution promotes parent runtime writes above child values | R1-F1.1–.20; closed by review 2 | **verified fixed** | Retained closure. Reran the 26 `sequence_referenced_state::root_runtime_writes` tests; checked reference entry's mutation isolation and the child-layer adoption. Guard, template, provider, preview, and invocation controls pass. | None. |
| R1-F2 — Sequence snapshots reconstruct file origins incorrectly from equal values | R1-F2.1–.26; closed by review 2 | **verified fixed** | Retained closure. Supplier-origin CLI tests, shared scope-snapshot tests, and Darkmatter's mixed-leaf and equal-value tests pass. `of_state` uses authored structure and recorded sources, with runtime writes recorded separately. | None; the separate proxy sibling is verified below. |
| R1-F3 — Provider selection revives cleared or isolated state through root references | R1-F3.1–.19; closed by review 2 | **verified fixed** | Retained closure. All 19 `sequence_masked_providers` tests pass. Selection reads the folded prediction; the removed raw enclosing-document lookup remains absent. | None. |
| R1-F4 — Null invocation setters disappear at child calls | Original rows plus R1-F4.27.1–.16, .28; closed by review 3 | **verified fixed** | Retained closure. Reran null-setter, nested sequence/group prep, failure-event, gate, and proxy controls. `CallSender` retains the invocation separately; the builder carries null setters above immediate inputs. | None. |
| R1-F5 — Empty child models use a displaced inherited model at launch | R1-F5.1–.17; closed by review 2 | **verified fixed** | Retained closure. Lifecycle empty-string/list model tests and provider preview/launch controls pass. Neither launch nor prediction restores the displaced inherited model. | None. |
| R1-F6 — Prompt fallback declarations bypass the shared shape contract | R1-F6.1–.21; closed by review 2 | **verified fixed** | Retained closure. Public declaration-shape and CLI wiring tests pass. Authored prompt declarations reach the shared validator, while sequence declarations retain grammar admission. | None. |
| R2-F1 — Lifecycle prep snapshots lose supplier, fallback, and isolation metadata | R2-F1.1–.33; closed by review 3 | **verified fixed** | Retained closure. All prep/gate supplier, fallback-chain, mapping, and isolation regressions in the 136-test control slice pass. Read the prepared loop sender and nested container event/gate constructors. | None; the proxy sibling did not regress these prep instances. |
| R2-F2 — Fallback error documentation promises a uniform error code | R2-F2.1–.7; closed by review 3 | **verified fixed** | Retained closure. Checked frontmatter/sequence references, caller and repo skills, and CLI diagnostic guidance against passing public/CLI declaration tests. They distinguish schema-first `parameters/invalid-type` from `sequence/invalid-type` and preserve existing error placement. | None. |
| R3-F1 — Container proxies construct child inputs using the wrong document scope | R3-F1.1–.29, including every fixed and clean ledger row | **verified fixed** | All 51 `container_proxy_state` tests and the 136 retained controls pass. Both firing-event constructors capture the container's sender once; prompt and sequence targets consume those layers unchanged. Every required row is checked below. | None. No partially repaired instance or new sibling found. |

### R3-F1 required instance audit

The tests named here are in [the Claudine CLI's container proxy suite](claudine/cli/tests/l1/container_proxy_state.rs). Names omit the common `container_proxy_state::` prefix. Each execution observes prompts delivered to a recording provider. Distinct `spec.md` contents distinguish a correct supplier from an incorrectly rebased file.

| Child ID | Site and input checked | Verification evidence and observed result |
| --- | --- | --- |
| R3-F1.1 | Nested sequence initialize/start/success proxy to prompt | `suppliers::nested_prompt_{initialize,start,success}` all read `ROOT-SPEC`. |
| R3-F1.2 | Nested proxy to approved sequence | `suppliers::nested_sequence` reads `ROOT-SPEC`. |
| R3-F1.3 | Root and child contribute different mapping leaves | `suppliers::nested_prompt_mapping` contains both `ROOT-SPEC` and `CHILD-NOTES`. |
| R3-F1.4 | Authored child topic differs from or equals received fallback | `fallbacks::nested_authored_{differs,equals}` preserves `child-authored` or authored `parent-default` through the target's prep. |
| R3-F1.5 | Nested proxy to sequence with explicit file input | `explicit_inputs::nested_sequence` reads `CHILD-SPEC`. |
| R3-F1.6 | Inline group proxy to sequence with explicit file input | `explicit_inputs::inline_group_sequence` reads `CHILD-SPEC`. |
| R3-F1.7 | Nested proxy to prompt with `./` and `../` file inputs | `explicit_inputs::nested_prompt_{beside,parent}` reads `CHILD-SPEC` and `ROOT-SPEC`, respectively. |
| R3-F1.8 | Inline group proxy to prompt with inherited scalar | `suppliers::inline_group_prompt` reads `ROOT-SPEC`. |
| R3-F1.9 | Inline group proxy to sequence with inherited scalar | `suppliers::inline_group_sequence` reads `ROOT-SPEC`. |
| R3-F1.10 | Inline group proxy to prompt with explicit file input | `explicit_inputs::inline_group_prompt` reads `CHILD-SPEC`. |
| R3-F1.11 | Root sequence proxy, omitted or explicit input | `suppliers::root_prompt_{omitted,explicit}` both read `ROOT-SPEC`. |
| R3-F1.12 | Child authors the root's file text, or authors it alone | `suppliers::nested_child_authors_{same_string,alone}` both read `CHILD-SPEC`. |
| R3-F1.13 | Child rewrites inherited file text with runtime `set` | `suppliers::nested_child_runtime_write` reads `CHILD-SPEC`; capture includes the write made after construction of the event sender. |
| R3-F1.14 | Child only took a fallback | `fallbacks::nested_fallback_only` lets the middle document's `middle-default` win. |
| R3-F1.15 | Group's declaring child authors the received fallback text | `fallbacks::inline_group_declaring_child_authors` retains authored `parent-default` as live state. |
| R3-F1.16 | Child sender isolates its authored topic | `fallbacks::nested_isolated` reads the target's `fallback`. |
| R3-F1.17 | Invocation null and typed setters on prompt target | `invocation::nested_prompt_{null,typed}_setter` reads `fallback` and `typed`. |
| R3-F1.18 | Invocation null setter through group and sequence target | `invocation::inline_group_sequence_null_setter` reads `fallback`. |
| R3-F1.19 | Immediate null input on sequence target, followed by another call | `invocation::nested_sequence_null_with` reads the leaf's authored `child`; the immediate input is not promoted to an invocation setter. |
| R3-F1.20 | Ordinary handoffs, container prep, document-loop prep | All 136 tests in `container_prep_state`, `null_invocation_setter`, `sequence_supplier_origin`, and `lifecycle_handoff_state` pass. |
| R3-F1.21 | Standalone/catalog group proxies to both target types | Four `suppliers::{group_file,catalog_group}_{prompt,sequence}` cases read `ROOT-SPEC`. |
| R3-F1.22 | Standalone/catalog group proxies to sequence with explicit input | Both `explicit_inputs::{group_file,catalog_group}_sequence` cases read `CHILD-SPEC`. |
| R3-F1.23 | Task-file inline sequence/group proxies to both target types | Four `suppliers::task_{sequence,group}_{prompt,sequence}` cases read `ROOT-SPEC`. |
| R3-F1.24 | Task-file containers proxy to sequence with explicit input | Both `explicit_inputs::task_{sequence,group}_sequence` cases read `CHILD-SPEC`. |
| R3-F1.25 | Prep controls for external group/task declarations | All eight `prep_controls` cases read `ROOT-SPEC` for inherited input and `CHILD-SPEC` for explicit input. |
| R3-F1.26 | External group/task proxy to prompt with explicit input | Four `explicit_inputs::{group_file,catalog_group,task_sequence,task_group}_prompt` cases read `CHILD-SPEC`. |
| R3-F1.27 | Body-task clone retains outer task metadata | Source invariant checked in `task/sequence.rs`: after constructing the body request, all five sender-derived fields are replaced from `own_inputs` plus runtime writes; `with` is cleared. The cloned outer metadata cannot decide the body's incoming layers. |
| R3-F1.28 | Approved sequence target's start reread | Source invariant checked: supplied layers become `called`, and `handed` prevents rebuilding them from task metadata. Every approved-sequence test above reaches start and passes. |
| R3-F1.29 | Ordinary task fallback inside proxied sequence | `fallbacks::nested_sequence_task_defaults` reads `row-default` over `parent-default`. The removed `TaskExecution::handoff` flag and `Sender::handoff` have no remaining production use. |

The source audit followed both proxy producers through [Claudine's sequence task executor](claudine/lib/src/composition/sequence/task/sequence.rs), [group executor](claudine/lib/src/composition/sequence/task/group.rs), and prompt request construction in [the task module](claudine/lib/src/composition/sequence/task/mod.rs). It also checked scope-sender constructors, task clones, owner/origin rewrites, and subsequent task/default consumers. The repair removes the misleading shared flag rather than extending its reach to descendants. No remaining constructor was found that rebuilds proxy layers from the target's or an outer task's document metadata.

## Unblocked Findings

None.

## Blocked Findings

None. No item meets the threshold for an author decision or a post-cycle human-review item.

## Recurrence

No finding in this review repeats an earlier defect class. The previously recurring supplier/fallback metadata class is closed across the required proxy, prep, ordinary task, body-task, and reread inventory. The repair's added task-fallback instance is verified under R3-F1.29; it is not an open sibling discovered by this review.

## Input robustness matrix

This repair changes transport of admitted values, not a document loader. The earlier fallback-declaration work remains in scope for regression checks. Its shared field validator refuses invalid whole declarations and reserved names with located typed errors before the affected document launches. Exceptions: omission and `{}` supply no fallback, and a null entry within an admitted mapping supplies no fallback for that key. Other entry values are data judged by the receiving schema.

Reran the public `declaration_shapes_tests` and the CLI declaration wiring tests. They distinguish absent, whole null, scalar, list, empty mapping, valid entries, null entries, and reserved names. Receiver-schema controls exercise valid and empty lists, one wrong element, and all wrong elements. `with` tests distinguish omitted/empty mappings, whole null and wrong whole types, and valid explicit null entries. Both public failures and CLI-rendered locations are asserted. The repaired proxy consumes those admitted layers without another parser.

Audited `Option`, serde defaults, `filter_map`, `as_object`, `unwrap_or_default`, and `.ok()` around the changed declarations and snapshot consumers. The mapping projections are fed by prepared/admitted values; null-entry filtering implements the documented exception. The optional selection-hint read is followed by the error-reporting preparation path. No new loader, duplicate-key policy, or format-syntax decision was added by this repair, so no separate document-shape matrix is needed here.

## Verification and acceptance coverage

Reviewed the spec and plan, all prior findings and repair inventories, the implementation record, changed source, relevant documentation and skills, and declared test targets. This review changed no production or test source. The existing spec bytes were left untouched. Review 3 received only its requested `next` property; its implementation claims remain unchanged.

Fresh Linux checks:

| Command or check | Result |
| --- | --- |
| In `claudine/`: `just test-slice 'test(/^container_proxy_state::/) \| test(/^container_prep_state::/) \| test(/^null_invocation_setter::/) \| test(/^sequence_supplier_origin::/) \| test(/^lifecycle_handoff_state::/)'` | 187 passed; 15.495 s execution; none reached five seconds. |
| In `claudine/`: `just test-slice 'test(/::child_inputs::tests::/) \| test(/::declaration_shapes::/) \| test(/^sequence_masked_providers::/) \| test(/^sequence_referenced_state::root_runtime_writes::/)'` | 88 passed; 6.560 s execution; none reached five seconds. This selects CLI declaration tests; the library module is selected separately below. |
| In `claudine/`: `just test-slice 'test(/::declaration_shapes_tests::/) \| test(/^sequence_child_inputs_agreement::/) \| test(/^sequence_task_providers::preview_and_launch::/)'` | 75 passed; 7.133 s execution; none reached five seconds. |
| In `darkmatter/`: `just test-slice 'test(/^inherited_frontmatter::/)'` | 14 passed; 0.123 s execution; none reached five seconds. |
| Four direct shipped-CLI probes with a recording Claude stub | Nested sequence and inline group, each proxying to a prompt or approved sequence, write `topic: source-write` immediately before the proxy. Each target authors `topic: target-authored` and preps a reader. Every target and its reader receives `target-authored`; all commands exit 0. |
| Root: `just check-tier-coverage claudine` and `just check-tier-coverage darkmatter` | Both pass, zero stranded tests. |
| `git diff --check` | Passes. |

Total fresh test evidence is **364 passing tests**, plus four successful CLI probes. The probes used temporary launch directories and homes, fixture-only configuration, minimal PATH with a recording provider, disabled audio, an unreachable private daemon endpoint, and a 15-second subprocess timeout. No real provider or terminal window was launched.

Both packages declare their consolidated L1 targets. The new proxy module is declared in the CLI's `tests/l1/main.rs` under its Unix recording-provider gate; it ran all 51 tests here. Supplier tests' `test-fixtures` feature is enabled by the canonical recipe and was exercised. The library declaration matrix is explicitly included as `declaration_shapes_tests` in the preflight module. No new test is hidden behind a nonexistent tier or undeclared target.

| Spec acceptance criterion | Verification level and evidence | Assessment |
| --- | --- | --- |
| 1: inherited router identity/topic, dispatch routes, returning prep | L1 recorded provider prompts and argv in lifecycle handoff tests; all proxy/prep container controls | Satisfied. |
| 2: per-call precedence, null, mappings, lists, explicit inputs | L1 public child-input preparation and CLI lifecycle/sequence cases | Satisfied. Fresh runtime-write probes also preserve target-authored values. |
| 3: sender-side isolation and lexical bindings | L1 shared-builder, registered-contract, container isolation, and null-mask controls; source audit of scope binding | Satisfied. |
| 4: mixed chains and runtime writes | L1 multi-hop lifecycle/fallback tests and same-value write cases | Satisfied. |
| 5: scalar/leaf origins and literal inherited text | L1 distinct-file supplier fixtures, mapping projections, Darkmatter origin tests, and no-command-execution assertions | Satisfied, including repaired container proxies. |
| 6: initial/refreshed reads, retry/resume/loops, unchanged file bytes | L1 lifecycle retention and filesystem assertions; approved-sequence start reread audit | Satisfied. |
| 7: fallback rank and provider/model preview/launch agreement | L1 task provider preview/launch tests, empty-model controls, null invocation tests, and R3-F1.4/.14/.15/.29 | Satisfied. |
| 8: inline/extracted equivalence and authored row paths | L1 retained sequence/reference tests, supplier suite, extracted group/catalog/task proxy and prep cases | Satisfied; earlier whole-suite evidence covers unchanged row-path cases. |
| 9: preview/preflight/execution agreement and passive lifecycle suppression | L1 `sequence_child_inputs_agreement`, root runtime-write and masked-provider suites | Satisfied. A passive preview intentionally does not follow a runtime lifecycle handoff. |
| 10: relevant suites, documentation/prompts, terminal stream ownership | Fresh L1 checks above; prior recorded full Claudine/Darkmatter runs, prompt rehearsals, and real-terminal L2 stream captures | Satisfied. Reused existing L2 evidence because this repair changes captured inputs, not rendering or terminal input. |
| 11: one library builder and Darkmatter merge | Source audit from sequence and lifecycle producers to `build_child_inputs`; shared `inherit_beneath`; L1 public boundary tests | Satisfied. The two container proxy arms supply their actual event sender. |

The immediately preceding repair records a full Claudine L1 run (17,613 passed, 16 skipped, no slow tests) and passing lint; its final additional test is included in this review's fresh 51-case proxy verification. Earlier full Darkmatter and focus-safe tmux L2 evidence remains recorded in the implementation log. These are reused records, not runs performed by this review. No acceptance criterion requires Level 3 keyboard/mouse evidence. Cross-OS evidence is left to CI and does not block readiness.

### Reported slow tests

None of this review's 364 tests reached five seconds on Linux. The following Windows/WSL2 observations are carried from review 3 as reported, not remeasured here. Missing historical names, isolated times, or final package times remain unknown; they do not create a finding or another performance cycle.

| Test or group | OS | Reported times | Recorded attempts/status |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | 6.22 s in separate package run; isolated figure absent | Separated rigs and reran sequentially; no code edit recorded |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 7.3 s overlapping; 4.9 s alone; 5.7 s package; final 5.80 s | Contention measurements and separate rig runs |
| `dry_run_body_mode::rejected_standalone_task_group_does_not_register` | Windows | 6.8 s overlapping; 5.3 s alone; 5.0 s package; final 5.22 s | Same measurements |
| `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | Windows | 8.4 s overlapping; 5.5 s alone/package; final 5.48 s | Same measurements |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 7.0 s overlapping; 5.4 s alone; 5.3 s package; final 5.36 s | Same measurements |
| `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | 6.1 s overlapping; 4.6 s alone; 5.2 s package; absent from final five | Measurement recorded |
| 85 CLI tests, individual names absent from prior review | WSL2 | 1096 overlapping slow cases reduced to 85; slowest 12 at 7.4–11.8 s package and 2.0–4.5 s serially | Representative isolation and sequential rig runs |
| `dry_run_root_probe::body_then_prompt_nonzero` / `body_then_prompt_fails_at_the_body` | WSL2 / Windows | 13.0 s overlapping to 3.98 s alone / 17.4 s module to 4.56 s alone | Representative contention measurements |
| New `root_runtime_writes` group, including `a_preflight_report_names_an_inherited_root_write_as_the_write` | Windows | Group 2.4–10.3 s package; named case 5.25 s alone; after idle measurement group 1.16–4.71 s, named case 3.74 s alone, module 8.8 s | Attempt 1: idle measurement. Attempt 2 for shared new-test cause: split supplier-origin live/dry cases, preserving assertions. No idle-rig case remained at five seconds |
| New `sequence_supplier_origin` cases | Windows | 3.6–5.5 s before; 1.33–2.58 s afterward; separate final package figures absent | Same two attempts; split 11 cases into 19 tests at that stage |
| Final overlapping repair groups | Windows / WSL2 | Windows CLI 684/7699; WSL CLI 939/8996; WSL library 18/8191; Windows Darkmatter 5/14304; WSL Darkmatter 1/14371 slow; individual names/times absent from review record | Previously reported contention; no independent evidence of a newly slow local test |

Earlier catalog-template and early-catch multi-entry cases were split and recorded below five seconds afterward. The shared-type baseline was 6.0/5.8 s in overlapping WSL runs and below five separately. Missing historical names or figures remain unknown rather than being promoted to findings or a new performance cycle.

## Implementation-record correction

Corrected the current Phase 3 summary and container-handoff bullet in `implementation-log.md`: they still said nested container proxies reconstruct the wrong sender and require repair. That is false after review 3's repair. The dated 2026-12-09 review 4 note names the corrected behavior and the source/187-test verification. Prior dated observations remain historical. This correction is not a finding or a human-review item.
