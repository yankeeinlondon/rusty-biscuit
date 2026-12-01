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
created: "2026-11-30T22:39:27+00:00"
spec: 2026-11-22-current-pid/spec.md
implemented: false
description: "A **feature** review of `2026-11-22-current-pid/spec.md`"
feature: "2026-11-22-current-pid/review-5.md"
previous: "2026-11-22-current-pid/review-4.md"
---

# Review 5 — Process IDs in `current`

**The feature is production ready under the specification.** Both previous findings are verified fixed, including all 23 child rows in their repair ledger. No new findings or author decisions remain. The focused verification ran 681 Level 1 tests and two Level 2 tests successfully; no Level 1 test reached five seconds.

## Previous Finding Verification

The required instances below come from [review 4's repair ledger](./review-4.md#finding-ledger), including the additional instances its repair discovered. Results in that ledger were treated as claims: I read the implementation and assertions and reran the corresponding tests. The two parent findings are followed by every required instance so the scope of verification is explicit.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R4-F1 — Sequence evaluation rejects declared PID fields | R4-F1.1–R4-F1.10 below. | **verified fixed** | Live CLI tests deliver the wrapper PID, observe an absent child before launch, and refuse a misspelled member. Composition requests carry Claudine's catalog and provider; rebuilt task states carry the provider-free invocation authority. | None. |
| R4-F1.1 — Referenced prompt approval | `prompt:`, `compose:`, explicit `agent:`, and `inline-compose:` targets; dotted read, parenthesized dotted read, child-null control, and typo. | **verified fixed** | `current_pid::sequence_values::{prompt_body,compose_body,agent_prompt_body,inline_compose_prompt}` all passed through live sequences, with provider input and launch assertions. | None. |
| R4-F1.2 — Root task inputs | First task and task after an earlier side effect; both valid wrapper forms, null child, typo. | **verified fixed** | `sequence_values::{root_with,later_root_with}` passed. `task_run.rs` now supplies `invocation.current_authority()` when constructing the task state. | None. |
| R4-F1.3 — Nested and referenced task inputs | Inline sequence child, parallel group leg, and referenced `kind: task`. | **verified fixed** | `sequence_values::{nested_child_with,group_leg_with,task_file_with}` passed all four probes. Both nested state builders use `TaskExecution::current_authority()`. | None. |
| R4-F1.4 — Group variables and shell timeout | Group input delivery and a PID-dependent timeout yielding a valid duration; typo refuses execution. | **verified fixed** | `sequence_values::{group_variables,shell_timeout}` passed. The timeout's opposite branch is invalid, so successful execution proves the expression was evaluated. | None. |
| R4-F1.5 — Existing expression routes | Direct body and metadata, root sequence, task guards, `prep`, loops, attempt and container scopes. | **verified fixed** | The `current_pid`, `task_guards`, `current_boundaries`, error-identity controls, and library current/loop tests passed. Separate resume and cancellation checks passed too. | None. |
| R4-F1.6 — Shell approval boundary | Direct and sequence command bytes, first/later task, container events, typed templates, and guard-only reads. | **verified fixed** | `current_pid::shell_approval_boundary` passed for both members, including `--yolo`; `sequence_values::shell_timeout::the_command_bytes_still_refuse_a_pid_read` passed. PID availability does not authorize command interpolation. | None. |
| R4-F1.7 — Sequence system prompt | Discovered `system-prompt.md`, both wrapper forms, null child, typo. | **verified fixed** | All four `sequence_values::system_prompt` tests passed and assert the delivered system prompt. `system_prompt/prepare.rs` uses the shared composition helper. | None. |
| R4-F1.8 — Direct-wrapper memory harness | `.goosehints` timeout reads the wrapper; opposite branch and misspelled member refuse launch. | **verified fixed** | All six `wrapper_memory_harness` tests passed. `overlay.rs` supplies the same catalog and provider as canonical composition. The ambient-model prerequisite is repaired as verified below. | None. |
| R4-F1.9 — Selector test input | Distinguish `(current.claudine_pid)` from `(current).claudine_pid`. | **verified fixed** | The selector test now passes the latter, which selects a null placeholder from bare `current`. The selector suite passed; sequence value tests independently prove the parenthesized dotted read works. | None. |
| R4-F1.10 — Ambient model in memory harness | Ordinary memory file, literal timeout, environment-selected model, and rebuild launch intent. | **verified fixed** | Memory harness controls and `passthrough_launch_intent_records_the_model_the_rebuild_resolves` passed. The recorded intent uses `hintless_launch_model`, sharing model resolution with the rebuild. | None. |
| R4-F2 — Unknown PID members lose their structured error at runtime boundaries | R4-F2.1–R4-F2.13 below. | **verified fixed** | CLI handlers receive `composition.unknown_current_member` and the full `err.detail.path`; Darkmatter reports retain their registered code. Editor protocol tests verify the registered code/detail metadata. | None. |
| R4-F2.1 — Existing task guard and loop gate | Task `when:` and nested loop gate, valid and typo controls. | **verified fixed** | `unknown_member_identity::{task_when,nested_loop_gate}` passed, preserving both error fields and event order. | None. |
| R4-F2.2 — Lifecycle failure publication | Direct and sequence `start` guard/action; direct `success` action. | **verified fixed** | The five corresponding `unknown_member_identity` pairs passed. Start failures reach `failure` then `finalize`; a success-action failure reaches only the existing finalization path. | None. |
| R4-F2.3 — Input and task-value wrappers | `prep.with`, task `with`, group variables, shell timeout. | **verified fixed** | All four typo/control pairs passed. The specific code and full path survive each existing wrapper; valid inputs execute. | None. |
| R4-F2.4 — Loop wrappers | Root, inline sequence, and group `while`, `until`, templated `max`, and staged action. | **verified fixed** | All twelve typo/control pairs passed. The library test `every_wrapper_of_an_unknown_current_member_keeps_its_code_and_path` also checks the public diagnostic snapshot and unrelated-error controls. Root post-pass failures do not fire a second terminal event. | None. |
| R4-F2.5 — Composition failures reaching handlers | `prep` body and referenced sequence prompt. | **verified fixed** | `unknown_member_identity::{prep_body,referenced_prompt}` passed. Their failure/blocked handlers receive the path as well as the code. | None. |
| R4-F2.6 — Conditions and transclusion | `::block`, `::file`, `::code`, collection opener `when=`, and transcluded interpolation. | **verified fixed** | The five CLI typo/control pairs passed. The shared lookup reads the typed page-block, transclusion, condition, and Markdown error carriers. | None. |
| R4-F2.7 — Collection callbacks | `::map` and `::filter` callbacks, successful callback, and unrelated callback failure. | **verified fixed** | Both CLI handler pairs and all five Darkmatter `callback_unknown_current_member` tests passed. Reports keep the specific code and original iteration path; division-by-zero controls keep `dm.collection.callback_failed`. | None. |
| R4-F2.8 — Editor code/detail assistance | Code completion and typo warning; detail completion and typo warning under a proving guard; other registered codes and unguarded controls. | **verified fixed** | `registered_error_codes` protocol tests passed against the installed Claudine artifact. `host_catalog` verifies the artifact publishes the runtime registry's codes and detail fields and is fresh. | None. |
| R4-F2.9 — Document-owned loop | A document's own `loop.until` after its provider pass. | **verified fixed** | `unknown_member_identity::document_until` passed for the typo and valid control. The surfaced failure preserves the existing completed-pass event ordering. | None. |
| R4-F2.10 — Interpolation inside repeated collection text | Valid PID and typo in a `::map` or `::filter` body, outside the callback. | **verified fixed** | Four additional direct CLI probes used a `prep` target containing a two-item collection. Both valid bodies exited 0; both typos exited 1 and the caller recorded exactly `composition.unknown_current_member current.claudine_pidd`. The lookup unwraps `MarkdownError::InIteration` before classifying its inner interpolation. | None. |
| R4-F2.11 — Other editor expression forms | Interpolated operands, guarded `then:` body, `err.cause`, literal bracket keys, and separate error/cause proofs. | **verified fixed** | Corresponding `registered_error_codes` protocol tests and all five `overlay::error_codes` unit tests passed. Proofs distinguish the selected error from its cause; unknown or unproven detail remains open. | None. |
| R4-F2.12 — Cause message documentation | The serialized cause message field. | **verified fixed** | The lifecycle guide now names `err.cause.message`, matching `DiagnosticCause` and the serde projection in Darkmatter's lifecycle context. | None. |
| R4-F2.13 — Editor root-catalog guard | The new error-code module must use Darkmatter's declared root name. | **verified fixed** | `undeclared_property::dmls_has_no_separate_root_catalog_or_evaluation_session` passed. The module imports `ERROR_GLOBAL` from Darkmatter's lifecycle registry. | None. |

Earlier findings have no open remainder: review 2 verified R1-F1 through R1-F7; review 3 verified R2-F1 and R2-F2; review 4 verified R3-F1 through R3-F3. This review additionally reran their relevant migration-guard, selector, location, strict-argument, launch-boundary, editor-site, and namespace-collision controls. No earlier review contains a human ruling. The author's decision to extend only `current`, preserve its shared base, and update the unreleased readers together remains unchanged.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No recurring defect was found. The repairs to catalog propagation and diagnostic identity hold across their required instances and the additional collection-body probes. This review found no unchanged instance, regression, or new sibling to carry forward.

## Input Robustness

Invalid registration data refuses the affected host/profile, with its available file or field location; it does not launch a provider. The checks below reuse the existing YAML loader, strict JSON loader, and field validators rather than introducing per-format defaults.

| Reader or validator | Default outcome and exceptions | Evidence |
| --- | --- | --- |
| Namespace envelope | Invalid shapes are refused. Omitted `extend` and Boolean `false` select ordinary mode; Boolean `true` selects extension mode. An empty extension is valid. | Seven public Simplified Schema envelope tests passed, including both YAML null spellings, quoted Boolean, number, empty string, list and mapping values. Installed namespace tests cover invalid envelopes, malformed documents, and authored locations. |
| Namespace membership and collisions | Ordinary `current` declarations, extensions of other roots, built-in collisions, and repeated extensions are refused. One valid extension and an explicit empty extension are accepted. | `host_namespaces` passed, including combined collisions in both orders and locally refused declarations participating in duplicate checks. Generated-record round trips and refusal controls passed. |
| Lifecycle artifact | Required fields are read strictly. `errors: []` and a code's `detail: []` explicitly mean no published codes or fields. The `code` must be nonempty, unique, and sorted; missing/null/wrong-type fields do not become empty collections. | `host_profile` public-result tests passed for round trips, missing `errors`, malformed entries, unknown fields, invalid detail elements, duplicate codes, duplicate JSON keys, stale hashes, and refused versions 1 and 2. The new fields use the same `required`, `array`, `object`, and `string` validators as existing artifact fields. Inspection found no permissive default or element filtering in the new reader. |
| Installed and compiled artifact agreement | Valid publication agrees with the compiled declarations; changing the internal catalog hash is still refused inside a consistently republished outer manifest. | Claudine's `host_catalog`, registration inventory, shipped artifact, and two installed-publication CLI tests passed. |

The `Option`, `.ok()`, and `unwrap_or_default()` sites in namespace loading were also inspected. They serve optional location recovery and the collision sweep's recovery of an already-refused declaration; they do not turn a failed admission into a usable host. The runtime and editor expression changes read a text grammar, so the configuration-field matrix does not apply to those expressions.

## Verification by Acceptance Criterion

| Criterion | Appropriate level and verification |
| --- | --- |
| 1. Real process identities and existing outputs | **Level 1.** CLI tests compare the wrapper's observed process ID and the fake provider's independently recorded child ID to lifecycle values, including spoofed environment variables. Existing environment-injection and JSONL presence/omission tests passed. Spawn results and lifecycle state share the same `child.id()` observation. |
| 2. Availability and cleanup | **Level 1.** Prompt composition and dry run see no child. Blocked launch, failed spawn, normal/failed child exit, post-spawn setup failure, and cancellation before/after launch have explicit checks. The cancellation tests synchronize on an action or launch marker before injecting the signal. |
| 3. Launch modes and fallback | **Level 1 plus Level 2 for inherited output.** Streaming, captured, wire and retained launch cases passed, including no fallback, successful fallback and refused fallback. Both detached tmux inherited-output retry tests ran: backend proof `run=2 skip=0 panic=0`. |
| 4. Attempt and container isolation | **Level 1, with inherited-output retry also at Level 2.** Retry, resume, loop, proxy, `prep`, sibling steps and overlapping group legs compare each event with its own launch. Container and task-input scopes read a null child even after earlier child work. |
| 5. Type and editor parity, selected host, passive reads | **Level 1 public API and language-server protocol.** Completion, hover, declaration targets, numeric use, nullable fallback and strict text-only rejection passed. Default/other-host controls gain no PID member. Bare `current` keeps null placeholders without refresh; `ctx` and `claudine context` exclude both members. |
| 6. Registration and integrity | **Level 1.** Published versus compiled catalog, republish, internal hash mismatch, reserved roots, built-in/repeated collisions and artifact refusal tests passed. |
| 7. Shell approval | **Level 1.** Both PID members remain refused as command bytes for direct and sequence composition, including `--yolo`. Guard-only reads and typed-template controls still work. |
| 8. Portable observation without discovery | **Level 1 and source inspection.** The common spawn helper records `Child::id()` before protocol setup, and the wrapper provider uses `std::process::id()`. PID reads do not perform process-table discovery; passive enumeration tests assert no refresh. This review ran on Linux. Cross-OS evidence remains with CI and is not a readiness condition here. |

No requirement in this feature concerns a terminal's keyboard encoder, so Level 3 is unnecessary. The two Level 2 tests use the harness's detached sessions and never request focus.

## Verification Runs

All commands used canonical nextest recipes from their package areas. Counts below are the nextest summaries, not inferred from the number of test functions or completion flags.

| Area and command | Result |
| --- | --- |
| Claudine: `just test-cli current_pid:: unknown_member_identity:: wrapper_memory_harness:: task_guards:: current_boundaries::` | 185 passed; none at or above 5 seconds. |
| Claudine: `just test-library host_catalog:: registration_inventory:: shipped_artifacts:: current error::tests:: looping::expression::` | 299 passed; none at or above 5 seconds. |
| Darkmatter: `just _test darkmatter --features effects-instrumentation,work-counters host_namespaces:: host_profile:: current_root_migration_guard:: lazy_roots:: callback_unknown_current_member:: expression_type_scope::` | 129 passed; none at or above 5 seconds. |
| Darkmatter: `just _test darkmatter-lsp --features effects-instrumentation registered_error_codes:: current_members:: current_member_diagnostics:: claudine_task_guards:: undeclared_property::` | 43 passed; none at or above 5 seconds. |
| Darkmatter: `just _test darkmatter-lsp --features effects-instrumentation current_member_sites:: overlay::error_codes::` | 8 passed; none at or above 5 seconds. |
| Claudine: focused CLI follow-up for two cancellation cases, resume, environment injection, three JSONL cases, two installed-publication cases and launch-model intent | 10 passed; none at or above 5 seconds. |
| Simplified Schema: `just _test simplified-schema --features work-counters,terminal kind_envelopes::namespace kind_envelopes::extend_belongs kind_envelopes::an_extension kind_envelopes::a_malformed_namespace` | 7 passed; none at or above 5 seconds. |
| Claudine: `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just _test_l2 claudine-cli --features terminal-tests,test-fixtures level2_lifecycle_retry_refreshes_interactivity_markers` | 2 passed, 1.209 and 1.212 seconds; tmux executed both. |

The four additional shipped-CLI collection-body probes described under R4-F2.10 each completed in 0.69–0.91 seconds. They used temporary homes and launch directories, the compiled fake Goose provider, and no real provider service. No source code or tests were changed by this review, so a new full-area build/lint run was unnecessary. Existing unrelated working-tree edits were preserved.

## Implementation Record Corrections

On 2026-11-30, I corrected the implementation log's two superseded decision-list entries in place and added a dated note. Unknown `current` members now have specific report and lifecycle codes, verified by the boundary, handler and editor checks. The inherited-output and cancellation checks initially omitted from Phase 3 were subsequently added and now pass. These are record corrections, not findings or human-review requests. The specification was left unchanged.
