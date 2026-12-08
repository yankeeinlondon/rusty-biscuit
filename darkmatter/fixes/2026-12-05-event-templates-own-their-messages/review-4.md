---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F5
      priority: high
      description: Remaining slow tests lack the required bounded remediation record
      result: already-fixed
    - id: R4-F1
      priority: high
      description: Schema-key and discarded-container producers still lose authored source captures
      result: already-fixed
    - id: R4-F2
      priority: high
      description: Discarded nested values are described as undeclared or removed parent properties
      result: already-fixed
human-review: true
human-in-the-loop:
    - "The slow-test finding (R1-F5) has stayed open through four reviews: close it for this fix, or keep repairing it?"
    - "The rule that a diagnostic keeps its source excerpt has no enumerated boundary: bound it with a guard test and a named exception list, or keep converting sites as reviews find them?"
    - "Should the next review be a closing review, limited to verifying the repairs, the guard, the test suites, and regressions?"
human-resolved: true
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-08T01:36:45-08:00"
spec: 2026-12-05-event-templates-own-their-messages/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-event-templates-own-their-messages/spec.md`"
fix: 2026-12-05-event-templates-own-their-messages/review-4.md
previous: 2026-12-05-event-templates-own-their-messages/review-3.md
next: 2026-12-05-event-templates-own-their-messages/review-5.md
implemented-by: claude/opus
repaired-on: "2026-12-08T06:54:55-08:00"
human-review-items:
    - "On the `compose` route an unreadable `timeout:` is located by reading the document again inside the error path, keeping the site only if that text writes the refused value (R4-F1.30); the alternative is carrying the source text on the execution request."
---

# Review 4: Event templates own their messages

The fix is **not production ready**. The previous terminal-capability repair is verified. The previously identified slow CLI workloads and missing Windows measurements are repaired, but the repair's added schema-test group still lacks the required completion record. Two newly verified siblings remain in the source-capture and typed-fact migrations: schema-key findings can lose source the run already holds, and discarded nested values can produce an explanation about the wrong property.

There are no author rulings in the earlier reviews. None of these repairs requires a new decision, a new classification, or a change to the existing optional-value recovery policy.

## Previous Finding Verification

The required instances below include the child rows added by the previous repairs. A new sibling is listed separately from the original instances that were repaired; it does not retroactively make their passing reproductions fail.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Human md lifecycle refusals bypass the event templates | R1-F1.1–R1-F1.8 | **verified fixed** | Re-ran `compose_lifecycle_grammar_refusals`, `schema_key_hints`, and the lifecycle producer checks. The six resume and two initialize-shell terminal cases pass. Inspected the retained classified conversions. | None of the original instances. |
| R1-F2 — Generated explanations still travel as quoted detail and display notes | R1-F2.1–R1-F2.78 | **verified fixed** | Sentence guards, configuration/schema producer tests, catalog verification, and the original diagnostic projection controls pass. The removed prose fields remain absent. | No original instance remains. R4-F2 is a newly found information-loss sibling of this migration and R1-F4, rather than a restored prose field. |
| R1-F3 — Authored body producers do not retain available excerpt context | R1-F3.1–R1-F3.35 | **verified fixed** | Body-excerpt, capture, occurrence, presentation, retained editor snapshot, missing-key, loop-refusal, and authored-site checks pass. The required removed-key and mismatch terminal captures pass. | No original instance remains. R4-F1 enumerates additional schema-key and container-value producers missed by the earlier sweep. |
| R1-F4 — Refusal projections discard facts needed to explain the repair | R1-F4.1–R1-F4.22 | **verified fixed** | Re-ran typed configuration/schema producers and inspected the preserved rules and operands. Catalog verification passes; the original repaired projections remain intact. | No original instance remains. R4-F2 identifies a separate `DroppedOptional` projection that still discards the offending child and replacement. |
| R1-F5 — Remaining slow tests lack the required bounded remediation record | R1-F5.1–R1-F5.7, R1-F5.8, R1-F5.9-md/-dmls/-seq/-d4/-prompt/-d4g, R1-F5.10–R1-F5.13 in review 3's repair ledger | **partially fixed** | Verified the 499-name isolated Windows inventory against the previous package inventory and the five-name final package list. The split sequence tests preserve both commands' assertions. The default-plan reuse test, schema-bundle verdicts, fixture shell-scrubbing test, shell controls, and spawn guards pass. Inspected the common cache implementation and all changed matrix guards. | The new Windows library group in R1-F5.13 reports only one measurement-only attempt and groups eleven identities without naming them. The benchmark identity in that group has the same incomplete attempt record. See the remaining inventory below. |
| R1-F6 — Ten shipped templates still read source line numbers | R1-F6.1–R1-F6.17 | **verified fixed** | Coordinate-admission tests, whole-catalog coordinate mutations, quantity controls, and the no-source-line catalog check pass. | None. |
| R2-F1 — Claudine frontmatter refusal siblings discard available authored sites | R2-F1.1–R2-F1.19 | **verified fixed** | Re-ran the source-bearing reporting tests, live/dry authored-site tests, supplied-value controls, and inline-compose mismatch checks. The original ordinary/exact-pointer wrong-value and missing-declaration cases pass. | No original instance remains. R4-F1 adds root unknown/removed-key problems and container-value captures that those earlier probes did not exercise. |
| R3-F1 — Automatic-color terminal test depends on an inherited color capability | R3-F1.1–R3-F1.13 | **verified fixed** | Checked each child against the code: explicit color depth reaches the child command; tmux link identifiers are unset separately; forced/plain controls remain; the zero-step fixture states its capability; report tests share the corrected environment; the eight WezTerm assertions now match marked, unnumbered excerpts. Re-ran the three tmux initialize-color cases, zero-step case, and seven tmux report cases. Inspected retained `/tmp/r3f2/after-*.log` and `sweep-*.log`: all ten Darkmatter WezTerm cases actually ran with `run=1 skip=0 panic=0` per log. The Claudine WezTerm helper explicitly supplies color depth while preserving terminal identity. | None. This review's two unavailable WezTerm selections are not counted as fresh executions. |

## Unblocked Findings

### R1-F5 — Remaining slow tests lack the required bounded remediation record (high; remaining instance)

**Authority: this review request's explicit slow-test readiness rule:** a recorded test at or above 5 seconds must be named and reported after the bounded remediation attempts; the request defines an attempt as investigating, changing the test or exercised code, and measuring again. Review 3's repair ledger, R1-F5.13, explicitly describes the Windows library group as “One attempt, measurement only” and says no code or test changed. It then declares all rows complete. This is not a request for general cross-OS proof or for eliminating every slow test.

**Class:** a still-slow group is closed before its required investigation and per-test record are complete.

The original open CLI and DMLS measurement work is now closed. Do not repeat its exhausted optimization attempts or its passing package runs. The remaining work is the library group the repair itself added:

| Child ID | Site / shape checked | Observed result | Expected result / remaining work |
| --- | --- | --- | --- |
| R1-F5.1–R1-F5.7 | Earlier closed groups and controls | Their changes and earlier passing evidence remain; the focused checks introduce no slow result | Closed; retain their spent budgets |
| R1-F5.8 | 499 Windows Claudine CLI identities | Both retained inventories contain the same 499 test names. Isolated figures are 2.216–5.023 s; the final package list names five still-slow tests | Closed; preserve the existing two-attempt exception |
| R1-F5.9-md/-seq/-d4/-prompt/-d4g | Split matrices, split trigger/validation commands, depth-four commands, approval fixture | Assertions/guards preserved. Current focused tests pass; the documented Windows after-results are below 5 s | Closed |
| R1-F5.9-dmls | Nested lifecycle error-field editor test | Windows isolated figures supplied; still-slow package result is explicitly retained | Closed; no third attempt |
| R1-F5.10–R1-F5.12 | Default-plan cache, record distinctions, earlier inventories | Canonical-content reuse keeps different schemas separate and per-document defaults independent. The two-launch test was split; the record distinguishes package and isolated figures | Closed |
| R1-F5.13a | Windows `darkmatter::l1 base_schema_end_to_end` group | Ledger reports eleven tests at 5.141–8.502 s in one package run, seven at 5.072–6.204 s in another; isolated group range 0.034–2.495 s. A parallel module reproduction reached 7.186 s once and 2.660 s next time. Individual slow identities and matched figures are absent | Name each affected test and retain its own package/isolated measurements. Finish the bounded investigation of the shared stall; record what any actual attempt changes, or identify evidence that an already exhausted cause applies. Do not start another broad performance campaign |
| R1-F5.13b | Windows `benchmark_fixtures::benchmark_manifest_matches_recorded_identities` | 5.335 s once; included in the same measurement-only group without its individual isolated result or completed attempt record | Include it in that same bounded investigation and named final record |

The new group must not be dismissed as making no process-directory context capture: `base_api()` in `darkmatter/lib/tests/l1/base_schema_end_to_end.rs` calls `request_support::cwd_context()`, which constructs a context at the process directory. That helper explicitly performs no repository discovery, so this observation alone does **not** establish the stall's cause or justify a speculative code change. Its constructor and any later work still need to be distinguished from process startup or host contention. The other named tests with exhausted budgets remain reported exceptions, not new repair work.

### R4-F1 — Schema-key and discarded-container producers still lose authored source captures (high)

**Authority: decision 3 says “A producer that proves an offending site in text it already holds must retain it and the available context,” and requires a multiline property's value to be marked whole. Requirement 4 requires the shared human/editor source content.** A realistic misspelling such as `promt: x`, a removed key in an authored schema, or an optional object containing an invalid child reaches the omissions below. An implementation-log note acknowledging the omission is not an author ruling or an exception to this requirement.

**Class:** a producer carries the location or discarded value forward without the retained property capture needed by its template's existing excerpt placement.

This document reproduces the advice omission without relying on any repository fixture:

```md
---
$schema:
  prompt: string
  "<string>": unknown
  $advise-unknown-keys: [agent]
promt: x
agent: goose
colour: blue
---
Body
```

Run `md compose --disable baseline-schema advice.md`. It succeeds and reports the right warning and `advice.md:6:1`, but no `promt: x` excerpt. Adding `--deny parameters/unknown` stops composition with the same omission. A parent containing `::file ./advice.md` also loses the child's captured context. `claudine compose --goose --dry-run advice.md` exhibits the same omission with a fixture-owned provider stub; no provider runs.

In Darkmatter, [key_advice_diagnostic](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/report_diagnostics.rs:796) creates the located warning without source text, and [apply_schema_validation](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/schema_validation.rs:759) still holds the document when it calls that path. In Claudine, [capture_validation_properties](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/frontmatter_excerpt.rs:184) restores sites for schema failures, [authored_value_sites](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/report_diagnostics/warning.rs:115) locates discarded values, and [verdicts](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/cli/src/commands/document_check/keys.rs:438) builds passive key findings. These are the capture boundaries to repair.

The sweep followed the capture into warning projection, policy refusal, child composition, Claudine's passive key records and live reporting, shared presentation, and hover in DMLS, the editor language server. It also checked all six callers of Claudine's shared dropped-value emitter and its scalar/container capture helper.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | Darkmatter `apply_schema_validation` → `ComposeWarning::schema_key_advice` → `key_advice_diagnostic` | Authored `promt: x`, successful composition | Correct line/column, no captured source | Retain the already loaded property's source and neighbors |
| R4-F1.2 | Same warning through blocking policy and error projection | Same document, `--deny parameters/unknown` | Stops with no excerpt | Preserve that capture when the warning becomes blocking |
| R4-F1.3 | Transcluded document's advice | Parent includes the same child | Correct child's link, no child's excerpt | Retain the child's capture, not the parent's text |
| R4-F1.4 | Claudine root passive advice | Same document through `compose --dry-run` | Correct warning/link, no excerpt | Same retained authored site |
| R4-F1.5 | Claudine `document_check::keys::verdicts` / `push_key_rows` | Inline YAML sequence task with `wth: {}`, then the same task in referenced `steps.yaml` | Both have correct key links and task trails; neither has an excerpt | Capture the authored task key in its own YAML file |
| R4-F1.6 | Same passive key reader/consumer, second near-miss spelling | Change only `wth` to `whem` in those two forms | Same omitted capture; suggestions remain correct | Preserve source independently of which suggestion was chosen |
| R4-F1.7 | Claudine live `SchemaValidation` → `capture_validation_properties` → `failure_diagnostics` | Root closed schema with `nmae: x`; root `legacy: removed(...)`; both together | Only file links, no line or excerpt; refusal still occurs before provider launch | Locate each offending key, including `offending_property` where the problem's instance path names its enclosing object |
| R4-F1.8 | Claudine `authored_value_sites` → live dropped-value emitter | Shared loaded-source probe: scalar, mapping, sequence, multiline scalar | Scalar has its line; mapping and sequence return no site; multiline scalar marks only `multiline: |` | Use the complete property anchor/range for each authored value; mark all lines of a multiline value |
| R4-F1.9 | Actual live dropped-container reporting | Optional `settings` containing an unknown child or removed child | Warning names only the file; source is available. The corresponding dry run shows the child line and neighbors | Retain the available original object site on the live route |
| R4-F1.10 | Six emitter callers: direct pre-validation, direct preparation, sequence root, task pre-validation, task preparation, initialized reread | First five pass `Some(source)` to the helper in row .8; initialized reread passes `None` | The first five share the mapping/list/multiline defect by the helper's public result. The initialized route deliberately supplies no authored site after possible rewriting; no independent failing authored-source reproduction was established there | Repair the common helper for the first five. Preserve the initialized route's refusal to borrow bootstrap text; this review adds no new requirement for a value without proven authoring provenance |
| R4-F1.11 | Clean Darkmatter error controls | Root and nested unknown/removed keys through `md compose` | Each marks its correct key with neighbors | Preserve |
| R4-F1.12 | Clean Claudine controls | Root unknown/removed keys through dry run; required wrong-type value through live and dry routes | Correct marked source and context | Preserve |
| R4-F1.13 | Clean editor reader | Same advice fixture through normal DMLS open, diagnostics, and plain-hover requests | Hover contains `▶ promt: x` and `agent: goose` | Preserve snapshot-scoped source; do not weaken hover to match a missing runtime excerpt |
| R4-F1.14 | Clean supplied-value control | Remove authored `promt`, supply it with `md --set '{"promt":"x"}'` | Setter attribution, file-only link, no fabricated excerpt | Preserve |
| R4-F1.15 | Shared presentation and machine consumers | Existing capture/occurrence/presentation tests and actual advice JSON | Present captures render; serialized messages contain no excerpt | Repair capture, keeping the renderer passive and machine messages unchanged |

The shared helper in row .8 was exercised in-process through the exported Claudine reporting API on one loaded document. Its observed results were `scalar: line 2`, `mapping: None`, `list: None`, and `multiline: line 7, marked text "multiline: |"`. The temporary probe and the DMLS probe were removed after execution. CLI reproductions are retained under `target/review4-source-sweep.txt`, `target/review4-key-sweep.txt`, and `target/review4-sequence-key-sweep.txt`.

The smallest repair is to capture at these existing detection/load boundaries using the existing property-site APIs, carry those captures with the occurrence, and add focused L1 regression assertions. No presentation-time file read, new excerpt renderer, coordinate-based template read, or new source store is necessary. Keep supplied/composed values without proven authoring sites unmarked.

### R4-F2 — Discarded nested values are described as undeclared or removed parent properties (high)

**Authority: decision 1 requires that removing prose fields preserve their information, specifically the typed reason, property, and constraints a message needs; requirements 1, 3, and 5 require the template to explain the actual event from proven facts.** Claudine drops an optional container after one of its children fails validation, then publishes the container's name as if it were the offending unknown or removed key. This gives the author a wrong explanation for ordinary nested frontmatter.

**Class:** a projection conflates the property removed by recovery with the child property that caused validation to fail, discarding the child's typed evidence before templates and handlers read it.

```md
---
$schema:
  settings:
    legacy: "removed(use keep instead)"
settings:
  legacy: x
---
Body
```

With a fixture-owned Goose stub, `claudine compose --goose doc.md` continues after dropping `settings` and prints: “`settings` has been removed from this schema. Remove it from the document.” But the schema declares `settings`; only `settings.legacy` is removed. The record has `reason: removed_key`, `property: settings`, and `consequence: dropped`, without the offending child or the schema's `use keep instead` replacement. Dry-run JSON publishes the same incorrect message and facts.

Replacing the child declaration with a closed object declaring `keep`, and supplying `settings: {keeep: x}`, produces the other wrong explanation: “`settings` is not a key its schema declares.” A valid `settings: {keep: x}` control is accepted. This is distinct from R4-F1: adding an excerpt cannot repair the record or lifecycle handler's incorrect fact selection.

Claudine's [DroppedOptional](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/error/mod.rs:4180) records the top-level value discarded by recovery. Its [dropped_optional_diagnostic](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/lib/src/composition/report_diagnostics/warning.rs:25) reporting function treats that top-level name as the validation failure's property. The fix needs both identities so the message can explain the actual child failure while accurately saying which optional value was discarded.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F2.1 | `drop_invalid_optionals_with_schemas`, authored pre-validation branch | Nested unknown and removed keys | Actual dry-run JSON: `property: settings`, `stage: pre_validation`; both incorrect parent explanations | Preserve the offending child's identity, suggestion/replacement, and the separate dropped-container identity |
| R4-F2.2 | Same function, override branch | Same invalid object supplied by a setter | Constructor retains the same restricted `DroppedOptional` fields and cannot retain the child or replacement; the CLI setter reproduction reaches composition instead, covered in .4 | Apply the same typed capture to this sibling; do not add another message parser |
| R4-F2.3 | `source_with_dropped_optionals`, composition branch | Put `{{ upper("x") }}` in the same authored child's value | Actual dry-run JSON: `stage: composition`, `via: frontmatter`; same two wrong explanations | Preserve the child and recovery facts through retry |
| R4-F2.4 | `options_with_dropped_optionals` | Supply the same object through `--set` | Actual dry-run JSON: `stage: composition`, `via: caller`; same wrong explanations, no child/remedy facts | Preserve those facts without inventing an authored site |
| R4-F2.5 | `post_shell_validate`, final drop constructor | Typed unknown/removed-key problem under an optional container | Inspected invariant: builds the same `DroppedOptional` fields as .1–.4; no offending-key, hint, or original problem survives. `drop_pointer` also omits an enclosing path with only one segment | Carry the same typed child evidence at this constructor too |
| R4-F2.6 | `dropped_optional_diagnostic` classification/detail projection | Every captured drop above | Uses the dropped top-level name as `detail.property`; copies no unknown-key suggestion or removed-key replacement; omits `pointer` for both codes | Preserve the actual failure's operands and describe which container recovery discarded |
| R4-F2.7 | `parameters/unknown` template, and live/dry consumers | Unknown child of declared `settings` | Title/message accuse `settings` of being undeclared; handler/report cannot identify `keeep` or suggest `keep` | Explain the unknown child and the discarded optional container accurately |
| R4-F2.8 | `parameters/removed` template, and live/dry consumers | Removed child of declared `settings` | Title/message say `settings` was removed; replacement advice disappears | Explain the removed child, its replacement, and the discarded container |
| R4-F2.9 | Clean ordinary validation controls | Same objects through `md compose` | Correct `/settings/keeep` or `/settings/legacy`, suggestion or replacement, and source | Preserve; a validator already supplies the facts needed |
| R4-F2.10 | Other dropped-value code arms | Existing typed producer/reporting tests and source inspection | Type/constraint failures retain validator or keyword evidence and an inner pointer; file-reference failures retain their typed reference failure. Near-miss advice is not a blocking validation problem and is not an ordinary drop | Keep these controls; do not change which optional values are discarded |

All five constructors were inspected; the two not independently reached by the CLI cases are explicitly distinguished from executed reproductions. Their common stored type cannot represent the evidence this finding needs. The six executed dry-run JSON cases (authored, setter, and interpolated, each with unknown/removed children) are retained in `target/review4-drop-facts.json`.

Recommend retaining the validation problem's relevant typed operands alongside the recovery's discarded property, then using them in these two template branches. This is a small extension of the existing typed projection, not a reason to reintroduce the native `reason` sentence, change the drop policy, or add another error code. Update declarations, producer contracts, handler/editor field information, and the existing gallery together.

## Blocked Findings

None. No finding waits on a human decision.

## Recurrence

R1-F5 is the unfinished reporting/investigation class from reviews 1–3. The previously open CLI and isolated-Windows work is now repaired; the remaining instance is the library group added by review 3's repair itself. It does not restart any exhausted CLI or editor startup budget.

R4-F1 is a **sibling missed by earlier sweeps**, not a regression introduced by the terminal-capability repair. Review 1's R1-F3 and review 2's R2-F1 repaired available-source loss, including ordinary wrong-value and exact-pointer captures, but did not sweep `schema_key_advice`, object-level unknown/removed problems, or the scalar-only `authored_value_sites` reader and its consumers. The complete remaining sites and clean controls are enumerated above.

R4-F2 is an **information-loss sibling** of review 1's R1-F2/R1-F4. Earlier repairs preserved typed schema rules and reference/configuration operands, but did not follow nested unknown/removed-key evidence through every `DroppedOptional` constructor and the two template decisions that consume its parent property. The constructors, projection, templates, and live/machine consumers are included here. No shared-prose field has regressed.

## Spec Coverage and Verification

Used the darkmatter, rust-testing, just, terminal-harness, OS, and Sniff guidance. Reviewed the spec, all three earlier reviews and repair ledgers, the current uncommitted repair, the shared passive verifier and rendering paths, source capture, lifecycle comparison/classification, generated contracts, documentation, and test target/tier selection. Level 1 below means in-process or isolated-process verification; Level 2 means execution and capture in an actual terminal.

| Requirement | Strongest relevant verification | Assessment |
| --- | --- | --- |
| Template-owned explanations, event-specific typed facts, preserved cause information | L1 real producer tests, sentence guards, actual CLI/JSON records, deterministic gallery | Original repairs pass; dropped nested unknown/removed operands fail as R4-F2 |
| Closed declarations, nested/map/index reads, unread-field accounting, inheritance, inactive-branch safety, literal inserted values | L1 public admission tests and whole-catalog mutation checks | Pass |
| Restricted `::code`, `::block`, `::map`, `template_value`, and `err.app` | L1 verifier/rendering tests and normal editor validation/completion requests | Pass |
| Captured anchors, multiline values, region/context limits, literal source, passive retained rendering | L1 capture/presentation tests, direct public-API shape probe, actual CLI captures | Shared mechanism passes; the producer omissions in R4-F1 remain |
| No source in machine/lifecycle messages; stable time, facts, fallback, and delivery | L1 occurrence, policy, lifecycle, CLI JSON, and gallery checks | Pass on exercised paths; R4-F2's wrong facts are faithfully propagated and still need repair |
| New resume/shell kinds, safe ordered changes, parent raisability, exact/family handling, no-launch behavior | L1 lifecycle producers; six resume and two initialize-shell real tmux regressions | Pass |
| Removed-key and mismatch source styling, automatic/forced/no-color output | L2 tmux runs; retained actual WezTerm captures for changed Darkmatter expectations | Appropriate level; R3-F1 repaired |
| DMLS completion, validation, stable snapshot hover, source parity | L1 ordinary protocol tests plus a temporary advice diagnostic/hover probe | DMLS retains the advice source; runtime advice does not, as R4-F1 |
| Documentation, generated inventory, and active-template agreement | Catalog check and source/documentation inspection | 156 templates and 170 active classifications verified |

No keyboard input behavior is specified, so Level 3 testing is unnecessary. Missing general cross-OS evidence is not a readiness finding.

Executed **466 L1 test executions** through `just test-slice`: groups of 47, 186, 89, 108, and 34, plus two temporary probes. All completed successfully; no individual test reached 5 seconds. The probes establish observed behavior, not passing acceptance for the defects. Both probe edits were removed and their files checked for a zero diff.

L2 selections completed with 23 nextest passes: **21 actual tmux executions and two capability-gated WezTerm returns**. The ten specified Claudine terminal regressions all actually ran and passed. The retained ten Darkmatter WezTerm logs additionally prove actual executions, separately from this review's unavailable-backend returns. All terminal work used detached harnesses; no window gained focus.

`just user-event-catalog --check` passes. `just check-tier-coverage darkmatter claudine` reports no stranded tests. Consolidated targets and the relevant feature selections were inspected. No full package suite or lint rerun was necessary for this review's record-only changes; the repair's recorded full gates are not presented as newly executed evidence.

### Reported slow tests

The repair's existing still-slow report remains relevant. Windows Claudine CLI (package before → after; isolated): `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` 7.989 → 5.807 s; 4.077 s; `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` 8.351 → 5.406 s; 4.190 s; `dry_run_body_sections::task_file_references_rewritten_sequence` 7.679 → 5.223 s; 4.004 s; `dry_run_body_mode::rejected_standalone_task_group_does_not_register` 6.838 → 5.214 s; 4.047 s; `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` 6.745 → 5.046 s; 3.536 s. Their shared process-work budget is exhausted. The isolated Windows inventory additionally names `dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` at 5.023 s, against its earlier package 5.982 s.

Windows DMLS: `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` package 5.887 → 5.765 s, isolated 4.021–4.266 s; `current_member_diagnostics::default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` package 5.207 s, isolated 3.949 s. The shared editor-startup budget is exhausted. WSL Claudine CLI: `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`, package 5.180 s, isolated 5.890 s; macOS Claudine CLI: `guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier`, package 5.004 s, isolated 2.622 s. The repair records those shared budgets as exhausted too. The original and repair ledgers describe the matrix splits, fixture changes, deadline seam, and deferred registration work; none is restarted here.

The incomplete Windows library group and its available measurements are listed once in R1-F5.13a–b above. This review did not rerun it or spend a new optimization attempt.

## Implementation Record Correction

Corrected the implementation log's claim that near-miss parameter advice has no source line. Direct normal, denied, and JSON `md` runs prove it has an authored line/column link but no excerpt. The replacement includes a dated verification note. That factual correction is not a separate finding or human-review item; the source-capture defect itself is R4-F1.

Only this review, the previous review's `next` link, and that implementation-log statement are changed by the review. The previous review's implementation claims are preserved. The spec is unchanged by this review.

## Repair

> **started at:** 2026-12-08T01:59:12-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F5 | Remaining slow tests lack the required bounded remediation record. **Class:** a test recorded at or above 5 s is closed before its identity, its package and isolated figures, and a completed investigate-change-measure attempt are on record. Scan: `grep` of the retained Windows logs under `target/slow-tests/repair3/` and the two published Windows JUnit files for the module and benchmark names (21 identities, five package samples) | fixed | The library group is under 5 s on Windows in two package runs after one attempt (maximum 2.244 s and 1.375 s; R1-F5.13a), every identity is named with its figures, and the cause is recorded as far as it was found. **Tests still at or above 5 s after their allowed attempts** (this cycle's package runs on the final tree; reported, not chased, and no attempt was spent on them this cycle because each group's budget was exhausted in earlier cycles; package before → now; alone). Windows `claudine-cli`, shared process-work group: `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` 5.807 → 6.465 s; 4.077 s. `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` 5.406 → 5.921 s; 4.190 s. `dry_run_body_sections::task_file_references_rewritten_sequence` 5.223 → 5.840 s; 4.004 s. `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` 4.763 → 5.131 s; 4.453 s (measured alone this cycle; it spawns `claudine setup` and `claudine doctor`, the same cause). `doctor::a_broken_repository_reference_without_a_claudine_file_is_a_located_error_in_both_formats` 5.046 → 5.122 s; 3.536 s. `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` 4.771 → 5.121 s; 3.714 s. `dry_run_body_mode::rejected_standalone_task_group_does_not_register` 5.214 → 5.113 s; 4.047 s. `doctor::a_repaired_home_exits_zero_and_a_second_run_changes_nothing` 4.645 → 5.107 s; 3.392 s. `dry_run_body_mode::referenced_registering_group_respects_capacity` 4.593 → 5.075 s; 3.763 s. Windows DMLS, shared editor-startup group: `registered_error_codes::nested_event_fields::wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` 5.765 → 5.210 s; 4.021–4.266 s. `current_member_diagnostics::default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` 5.207 → 5.161 s; 3.949 s. WSL `claudine-cli`: `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` 5.180 → 5.080 s; 5.890 s. macOS `claudine-cli`, shared process-work group, fast alone and slow only in this package run: `compose_schema_cli::a_required_property_violation_stops_before_lifecycle_actions_under_existing_recovery_policy` 3.974 → 5.705 s; 1.880 s. `compose_schema_cli::compose_caller_file_resolves_from_the_launch_directory_for_every_schema_shape::settled_union_inside_a_repository` 3.562 → 5.290 s; 2.045 s. `…::settled_union_outside_a_repository` 3.516 → 5.253 s; 1.942 s. `…::single_schema_inside_a_repository` 3.353 → 5.216 s; 1.566 s. `…::single_schema_outside_a_repository` 3.213 → 5.036 s; 1.651 s (the same five ran at 3.503–4.767 s in this cycle's interrupted macOS run of the same tree; alone figures in `target/slow-tests/repair4/macos-compose-schema-alone.log`). No longer at 5 s: macOS `guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier` 4.727 s and Windows `dry_run_dropped_optionals::a_referenced_documents_body_step_refuses_its_invalid_optional` 4.001 s. Linux: none in either area |
| R1-F5.1–R1-F5.7 | Earlier closed groups and controls; retain spent budgets | already fixed | Closed by review 4's own verification table; nothing rerun as a group and no budget restarted. This cycle's Linux `just test` runs in both areas and the Windows `darkmatter` package run show none of them at or above 5 s |
| R1-F5.8 | 499 Windows Claudine CLI identities; preserve the two-attempt exception | already fixed | Review 4 verified the 499-name inventory and the five-name final list; the two-attempt exception stands and no third attempt was made. Still-slow names are in the Outcome's slow-test list |
| R1-F5.9-md/-seq/-d4/-prompt/-d4g | Split matrices and commands; closed | already fixed | Review 4 verified the splits and guards; untouched this cycle |
| R1-F5.9-dmls | Nested lifecycle error-field editor test; no third attempt | already fixed | Review 4 accepted the retained Windows figures; no third attempt made. One DMLS assertion this cycle was put in its own test (2.0 s) because adding it to `wrapper_and_aggregate_facts_reach_nested_lifecycle_fields` took that test to 4.8 s on Linux; the original is back at 3.0 s |
| R1-F5.10–R1-F5.12 | Default-plan cache, record distinctions, earlier inventories; closed | already fixed | Review 4 verified the cache, the record distinctions, and the earlier inventories; untouched this cycle |
| R1-F5.13a | Windows `darkmatter::l1 base_schema_end_to_end` group: name each test with package/isolated figures; finish the bounded investigation of the shared stall | fixed | **Attempt 1 of 2 (attempt 2 not needed).** Investigated with four Windows legs and no product change (`target/slow-tests/repair4/win-inv1-cheap6.log`, `win-inv2-module-width3.log`, `win-inv3-module-probe.log`, `win-inv4-neighbors-probe.log`; the probe printed time since process creation and CPU time at each test's first and last line, and was removed, `git diff` of the test file empty). Found: test bodies take 0–0.68 s with matching CPU; for 17 of the 20 tests 0.18–0.47 s (once 2.0 s) passes between process creation and the first test line with under 16 ms of CPU, and Nextest's launches of them come one after another, so a test started with ten slots counts up to nine other launches. The 26 tests sorting before the module ran at 0.05–0.23 s in the same leg, so it is not first use of the binary or archive extraction; six stalled tests never call `base_api()` or `cwd_context()`, so it is not context construction, repository discovery, or file access. **Not identified:** what delays those launches (Defender or another process-creation observer is plausible, unproven). No exhausted budget applies: this module spawns nothing. Changed: `.config/nextest.toml` gains the Windows-only group `darkmatter-windows-base-schema = { max-threads = 3 }` with a `cfg(windows)` override on `binary_id(darkmatter::l1) & test(/^base_schema_end_to_end::/)`; it bounds the launch queue and names no contended resource. No test renamed, merged, skipped, or re-tiered. Measured after (`win-a1-module-parallel.log`, `win-a1-package.log`: 14,278 passed, 0 failed): module maximum 2.244 s in the package run (8.502 s and 6.204 s before) and 1.495 s module-parallel (7.186 s before). One sample of each. Per test, Windows seconds, package run A / package run B / alone / after in package: `base_style_schema_validates_nested_values` 5.141 / 3.531 / 0.267 / 0.894; `claudine_catalog_resolves_from_its_bundle` 6.215 / 4.224 / 1.092 / 1.193; `claudine_registration_load_does_fixed_work` 7.008 / 4.029 / 2.495 / 1.220; `claudine_schema_accepts_loop_controls_and_lifecycle_concerns_together` 7.635 / 4.732 / 1.256 / 2.039; `claudine_schema_accepts_typed_lifecycle_stack` 7.751 / 6.025 / 1.250 / 2.244; `claudine_schema_rejects_malformed_lifecycle_stack` 7.853 / 6.204 / 0.754 / 1.466; `document_schema_definitions_override_baseline_properties` 7.481 / 5.622 / 0.553 / 1.598; `nested_mapping_object_matches_inline_object_literal_json_schema` 7.547 / 5.501 / 0.664 / 1.198; `schema_document_transcludes_same_file_as_library_source` 8.502 / 5.927 / 1.153 / 1.533; `sequence_union_arms_accept_nested_mapping_object_shapes` 6.715 / 5.143 / 0.201 / 0.760; `shipped_base_schema_exposes_the_nullable_generated_ctx_cwd_contract` 6.656 / 5.072 / 0.036 / 0.631. Those are run A's eleven; run B's seven are the last seven of them less `sequence_union…` plus it, as the figures show. The other nine module tests never reached 5 s (run A 0.705–4.908 s, after 0.220–1.819 s). Sources: `target/slow-tests/repair3/xc-windows-darkmatter.log`, `xc-windows-darkmatter-rerun.log`, `win-darkmatter-lib-alone.log`. Side effect: four `callable_catalog_validation` tests that start beside the module ran at 2.23–2.31 s (0.06–0.07 s before). The earlier record's "no process-directory capture" is corrected: `cwd_context()` reads the process directory, without discovery. Windows launch facts added to the `os` and `rust-testing` skills |
| R1-F5.13b | Windows `benchmark_fixtures::benchmark_manifest_matches_recorded_identities`: same investigation and named record | fixed | A bystander of the same queue: its body takes 0.045 s alone. Windows package 5.335 s (run A) and 4.112 s (run B) before, 5.859 s module-parallel; after the group, 1.152 s in the package run and 0.372 s module-parallel. Not in the group itself |
| R1-F5.13c | Sweep: `benchmark_fixtures::prop_extract_headings_line_matches_naive`, 5.804 s in the retained module-parallel Windows run (4.281 s and 4.086 s in the two package runs); a bystander of the same stall the earlier record omitted. Expected: named in the same record | fixed | Same bystander effect: 4.281 s and 4.086 s in the two package runs, 5.804 s module-parallel before; 1.284 s in the package run and 0.480 s module-parallel after |
| R4-F1 | Schema-key and discarded-container producers still lose authored source captures. **Class:** a producer that proves an authored property or body site in text it already holds publishes only the coordinates (or the discarded value's first token), so the template's `::code {{ err.location }}` placement has no retained site to render. Scan: `grep -rnE 'DiagnosticSource::at\(\|DiagnosticSource \{'` (located constructors: 37 darkmatter lib, 6 cli, 6 dmls, 10 claudine lib, 25 claudine cli) against `grep -rnE 'with_excerpt\(\|with_captured\|::anchored\(\|anchored_line\(\|\.retaining\(\|with_site\(\|CapturedSite::'` (74, 2, 4, 24, 6); 130 of 156 templates place `::code {{ err.location }}`, none places a related or cause site | fixed | Every reviewed row is fixed or a passing control, the seven candidates were probed and six were defects, and the live-versus-dry comparison of Claudine's routes added R4-F1.25–R4-F1.31. Two locator families were closed by call-site list (15 timeout sites, 15 shell-approval sites; each located, or holding no document text or property identity). Three existing expectations moved with the behavior and keep their other assertions: the `dm.schema.near_miss_key` plain snapshot gained its excerpt, `compose_lifecycle`'s event helper no longer counts a quoted `info: "event:…"` source line as an event, and three `inline_prompt_shell_preflight` tests plus three `prepare` unit tests now expect the refusal at the authored `prompt` key instead of no link. Full gates in the Outcome |
| R4-F1.1 | Darkmatter `apply_schema_validation` → `schema_key_advice` → `key_advice_diagnostic`: retain the property's source and neighbors | fixed | `key_advice_diagnostic` now receives the loaded text of the document being validated and sets the property capture before the event is attached, only when the problem has a line. `md compose --disable baseline-schema advice.md` now follows `advice.md:6:1` with `▶ promt: x` between its neighbors. Tests: `schema_key_hints::compose_near_miss_advice_shows_the_authored_key_and_edit_once`, `supplied_value_origin::key_advice_on_a_supplied_value_has_no_position` (capture marks the authored key and shares the loaded text) |
| R4-F1.2 | Same warning through blocking policy (`--deny parameters/unknown`): capture preserved | fixed | No second defect: the blocking projection clones the warning's finding. `schema_key_hints::denied_near_miss_advice_shows_the_authored_key_and_edit_once` asserts the full site block once with exit 1 |
| R4-F1.3 | Transcluded document's advice: child's capture, not the parent's text | fixed | The text is taken from the `Markdown` passed to that validation call (`located_text`, shared with `problem_origins`). `compose_body_excerpt_context::key_advice_in_a_transcluded_child_takes_its_neighbors_from_the_child` asserts the child's lines and the absence of the parent's |
| R4-F1.4 | Claudine root passive advice through `compose --dry-run`: same retained site | already fixed | Covered by R4-F1.1: Claudine passes Darkmatter's warning through with its capture on both routes. Pinned by `dry_run_schema_key_occurrences::a_dry_run_root_advice_shows_its_key_between_its_neighbors` (the review's document; JSON `message` holds no `promt: x`) and `a_live_root_advice_shows_its_key_between_its_neighbors`. The live test omits the `"<string>": unknown` line: with it the live route prints the warning and excerpt and then stops with `schema/malformed` ("The baseline schema is not a simple object schema"), a separate behavior outside this class that was not investigated |
| R4-F1.5 | Claudine `document_check::keys::verdicts` / `push_key_rows`, inline and referenced `steps.yaml` task key `wth`: capture the task key in its own YAML file | fixed | `positions.rs::retain_schema_keys` keeps each located key's property site, from `locate_schema_keys` and from `judge_keys`. Tests `an_inline_near_miss_key_shows_its_line_between_its_neighbors` (`seq.yaml:6:5`) and `a_referenced_near_miss_key_shows_the_lines_of_its_own_file` (`steps.yaml:5:5`, neighbors from `steps.yaml`); the module's 199 occurrence-count tests still pass |
| R4-F1.6 | Same reader, second near-miss spelling `whem`: source independent of the suggestion | fixed | Same code. `an_inline_key_near_another_declared_key_shows_the_same_site` and `a_referenced_key_near_another_declared_key_shows_the_same_site` (`whem`, suggestion `when`) |
| R4-F1.7 | Claudine live `SchemaValidation` → `capture_validation_properties` → `failure_diagnostics`: locate root unknown/removed keys, including `offending_property` | fixed | New `offending_pointer` (path plus offending key) used by `frontmatter_block_spec`, `capture_validation_properties`, both `failure.rs` lookups, and `error/user_events.rs`. Tests in `authored_site_context`: `a_live_undeclared_root_key_shows_its_line_between_its_neighbors` (`doc.md:5`, `▶ nmae: x`), `a_live_removed_root_key_…`, `each_live_refused_root_key_shows_its_own_line`; each asserts no provider launch. The live "before" rests on the review's retained captures |
| R4-F1.8 | Claudine `authored_value_sites`: scalar, mapping, sequence, multiline scalar all sited; multiline marked whole | fixed | `authored_value_sites` builds each site from `CapturedSite::frontmatter_property` / `data_property`. `a_drop_captures_the_whole_authored_property_of_every_value_shape` (Markdown and YAML): the scalar keeps its value column, mapping and list are located at the key with every line marked, the block scalar marks its three lines, and all sites share one `Arc` |
| R4-F1.9 | Live dropped-container reporting retains the original object site | fixed | Through R4-F1.8. `dry_run_dropped_optionals::a_dropped_mapping_shows_its_whole_property` and `a_dropped_mapping_holding_a_removed_key_shows_its_whole_property` assert the real run and the dry run. **Decision:** both routes now show the same site for a dropped container (link at the key, every line of the property marked); the dry run's location therefore moved from the first child's line to the key's line. Alternative: leave the dry run on the first child. Chosen for parity; no existing test asserted the old coordinate. A scalar drop keeps its value coordinate |
| R4-F1.10 | Six dropped-value emitter callers: first five repaired through the helper; initialized reread keeps supplying no site | fixed | Shared helper plus wiring. Proven by spawn: direct pre-validation (the R4-F1.9 tests), direct preparation (`a_mapping_dropped_at_composition_shows_its_whole_property`), sequence root (`a_sequence_roots_dropped_mapping_shows_its_whole_property`). The two task routes pass `Some(source)` to the same helper and have no spawn of their own. The initialized reread still passes `None`: `a_mapping_dropped_after_initialize_shows_no_authored_lines`. Supplied control: `a_callers_dropped_mapping_shows_no_authored_lines` |
| R4-F1.11 | Control: Darkmatter root/nested unknown/removed keys through `md compose` keep their marks | clean | `schema_key_hints::compose_reports_a_removed_key_from_its_shipped_template_in_plain_and_json` still passes; new `nested_unknown_and_removed_keys_mark_their_own_lines` asserts `doc.md:8:3` marks `nmae: x` and `doc.md:9:3` marks `old: 1`, each with neighbors |
| R4-F1.12 | Control: Claudine root unknown/removed keys (dry run) and required wrong-type (live and dry) | clean | Existing live wrong-type test kept; added `a_dry_run_undeclared_root_key_keeps_…`, `a_dry_run_removed_root_key_keeps_…`, `a_dry_run_wrong_typed_value_keeps_…` in `authored_site_context` |
| R4-F1.13 | Control: DMLS hover keeps snapshot-scoped source | clean | No DMLS source changed. New `schema_key_diagnostics::near_miss_advice_hover_marks_the_snapshot_key_between_its_neighbors`: plain hover shows `▶ promt: x` between its neighbors, no body line, range equal to the diagnostic's |
| R4-F1.14 | Control: supplied value (`md --set`) keeps setter attribution and no fabricated excerpt | clean | `attributed_to_supplier` clears the line and the capture is gated on it. New `schema_key_hints::near_miss_advice_on_a_setter_value_shows_no_authored_line`: setter attribution, file-only link, no excerpt |
| R4-F1.15 | Shared presentation and machine consumers: renderer stays passive; serialized messages hold no excerpt | clean | No renderer or presentation code changed. `compose_reports_near_miss_advice_as_a_warning_and_still_succeeds` reads the real `--output json` record: location 6:1 unchanged and `message` holds none of `promt: x`, `::code`, `▶`. The same check was added for the call, untyped-source, style, refused-command, and timeout records |
| R4-F1.16 | Sweep: Claudine live nested unknown/removed key under an ordinary-named object (`settings: {keeep: x}` on a required closed object); `capture_validation_properties` fallback and the two `failure.rs` lookups key on the enclosing object. Expected: mark `settings.keeep` | fixed | Same three lookups as R4-F1.7. `a_live_undeclared_nested_key_marks_the_member_and_not_its_object` and `a_live_removed_nested_key_marks_the_member_and_not_its_object`: link `doc.md:7`, the member marked, no `doc.md:6` |
| R4-F1.17 | Sweep: Claudine `selected_key_rows`, near-miss key on a data-selected row file (YAML, JSON, JSON5, JSONL). Expected: capture the key in the row's own file | fixed | Reproduced first (`a_json5_rows_near_miss_key_shows_the_lines_of_the_row_file` failed with no rows). `retain_schema_keys` covers the JSON family through `located_in`. Tests for YAML, JSON, JSON5, and JSONL row files, each asserting the row file's own lines |
| R4-F1.18 | Sweep candidate: Darkmatter call advisories (`advisory_warnings` in the call precheck) located from held text without an excerpt. Expected: probe; capture if the site is proven | fixed | Probe: a body call advisory ended at `call.md:12:13`; now shows the marked line with caret and neighbors. `advisory_warnings` uses the `Locator::excerpt` factored out of `member_candidates`. Test: `compose_call_warnings::a_category_3_call_composes_with_one_warning_per_argument` |
| R4-F1.19 | Sweep candidate: untyped `::map`/`::filter` source warning (`collection/untyped-source`). Expected: probe whether its line is a proven authored site; capture if so | fixed | The site is provable: the body map projects the source span into the loaded text. Now shows `▶ ::map unknown`, also through a parent `::file`; where the map does not prove the site it keeps the old line and shows nothing. Test: `compose_body_excerpt_context::a_recovered_untyped_collection_source_shows_its_opener_and_neighbors` |
| R4-F1.20 | Sweep candidate: shell-block parse/unterminated failure with an authored span (`shell_block_source`). Expected: probe; capture from the authored span | fixed | `shell_block_source` attaches the authored span's excerpt. Test: `compose_body_excerpt_context::a_malformed_shell_block_command_shows_its_marked_line_and_neighbors` (root and transcluded child). The `Unterminated` variant has no production constructor (declared in `shell_blocks/types.rs`, built only in tests), so it has no test of its own; an unclosed block already showed its excerpt through another path |
| R4-F1.21 | Sweep candidate: `md` style problems from the document's own `style:` key (`CliStyleInputs::source_of`). Expected: probe; capture if the authored text is held | fixed | `CliStyleInputs` keeps the shared loaded text and `captured_of` cuts the `style.<key>` property only when the site proves the reported line. Test: `render_style_acceptance::a_style_finding_shows_the_authored_key_of_its_own_layer` |
| R4-F1.22 | Sweep candidate: Claudine dry-run records built from a carried position instead of a `locate_*` call (four sites in `document_check/mod.rs`). Expected: probe each; capture where the root text proves the coordinate | fixed | `positions.rs::carried_position` / `held_line` use only text the check holds; `task_error_source` and `authored_read_source` use them, and the blacklisted-shell row takes the authored excerpt as the live route does. Tests: `a_dry_run_unparsable_sequence_file_shows_the_line_its_parser_stopped_at`, `a_dry_run_retired_name_read_shows_its_body_line_between_its_neighbors`, `a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does`; three `dry_run_check` human snapshots gained their excerpts. The Markdown-load YAML site uses the same helper but no input reached it |
| R4-F1.23 | Sweep candidate: Claudine live `SequenceSite` records whose callers pass a default report context. Expected: probe; capture where the site's file text is held | fixed | A malformed task already showed its excerpt live. A live parse failure had coordinates only: `SequenceSite` gained `captured`, set where the parser holds the text. Tests: `a_live_unparsable_sequence_file_shows_the_line_its_parser_stopped_at`, `a_referenced_unparsable_sequence_file_shows_its_own_lines` |
| R4-F1.24 | Sweep candidate: Claudine dry-run sites are zero-width, so a located multi-line property marks one line. Expected: probe; mark the whole value where the property is the site | fixed | `located_in` marks from the located byte through the end of the property's value, so a property site marks every line (`a_refused_task_marks_every_line_the_task_spans`; two snapshots updated). A single token inside a value keeps one line, which is correct for a token site |
| R4-F1.25 | Found late: a `--style` file's keys were published with coordinates only | fixed | `LoadedStyleFile` carries the parsed document's shared text and `captured_of` marks the positioned line (one line for a multi-line value); asserted in `render_style_acceptance::a_style_finding_shows_the_authored_key_of_its_own_layer`, which also asserts a setter value shows no marked line |
| R4-F1.26 | Found late: Darkmatter lifecycle `when:` call findings (`reject_incompatible_calls`) were located in the authored text without a capture | fixed | Warning asserted in `compose_call_warnings::a_category_3_call_composes_with_one_warning_per_argument`; rejection in `a_rejected_lifecycle_call_shows_its_authored_line_between_its_neighbors` (`doc.md:6:15`). The retained text is copied once per check, only when a finding is located, because the function takes `Option<&str>` on a signature Claudine also calls. No Claudine expectation moved |
| R4-F1.27 | Found late: Claudine live refusal of a frontmatter command showed a line and no excerpt, on five routes (blacklisted, no approver in `compose`, sequence step through the graph audit, root body step, root `sequence: "$(…)"`) and for an interactive decline | fixed | `locate_refused_command` wraps the refusal with its property excerpt and `located_approval_refusal` lets selection answer from that wrapper; the graph audit and the sequence shell runner call it. Tests in `authored_site_context`: `a_live_refused_frontmatter_command_…`, `a_live_unapproved_frontmatter_command_…`, `a_live_sequence_steps_unapproved_frontmatter_command_…`, `a_live_root_body_steps_unapproved_frontmatter_command_…`, `a_live_unapproved_sequence_source_command_…`, with setter-supplied controls showing no document line. The interactive decline is proven only at the locator (`refused_command_sites::*`); no terminal run was made. A nested sequence source command stays unlocated: the graph publishes it without a property identity |
| R4-F1.28 | Found late: Claudine live `lifecycle/removed` for a retired name read (prompt body, frontmatter, a sequence task's document, a sequence root's lifecycle) had no line or no excerpt | fixed | `locate_removed_read` and the lifecycle binding capture; four `a_live_…retired_name_read…` tests, the task one asserting the handler still reads `line=5 column=5` |
| R4-F1.29 | Found late: eight early sequence refusals were file-only on the live route though the dry run located them (unknown source operator, Markdown row with its own action, `kind: list` run as a sequence, reserved `with` key, misplaced root `when`, wrong-shaped root lifecycle value, malformed task `when`, `interactive: true` on the root) | fixed | `locate_sequence_refusal` at the early stops; `SequenceInteractiveRejected` is admitted to the document-failure rendering route (rendering only; code `sequence/not-allowed`, exit, and refusal before launch unchanged). One test per case in `authored_site_context`, each comparing the live run with the dry run. Seen and left: four pairs differ only in column between live and dry (for example `doc.md:4` and `4:11`), both with excerpts; a `_loop_*` body read, a blacklisted lifecycle `shell` action, and a lifecycle verb error are unlocated on both routes, so no site is proven |
| R4-F1.30 | Found late: an unreadable `timeout:` was unlocated on the live route (compose, proxied target, sequence prompt task) or file-only (a task's own `timeout:` in the sequence file) | fixed | `HarnessError::InvalidTimeout` carries an optional captured site filled by `locate_timeout_refusal` only when the key is not supplied and the document writes the refused string; the proxied route uses the target's retained text; the inline task value is located from the graph's captured bytes (`sequence/invalid-type` kept). Tests: `a_live_unreadable_timeout_…`, `a_live_proxied_targets_unreadable_timeout_…`, `a_live_sequence_prompt_tasks_unreadable_timeout_…`, `a_live_shell_tasks_unreadable_timeout_…`, handler tests reading `line=3 column=10` with a message free of the excerpt, and supplied-value controls. **Decision (human-review item):** on the `compose` route the parse boundary holds only composed frontmatter, so the locator reads the document again inside the error path and keeps a site only if that text writes the refused string; the alternative is carrying the source text on the execution request. Seen, outside this class: the dry run reports no finding for a `shell:` task's bad `timeout:` |
| R4-F1.31 | Found late (candidates): `session/conflict`, `agent/unsupported`, and `agent/missing` refusals print origin rows and no excerpt | clean | Their templates place no `::code` and the records carry the origins as `related`, which no template places (`error/user_events.rs`); probed live and dry for the timeout conflict |
| R4-F2 | Discarded nested values are described as undeclared or removed parent properties. **Class:** a projection publishes the subject that recovery or aggregation acted on (the enclosing value) as the failing property, and drops the validator's typed evidence for the member that actually failed. Scan: `grep -rn 'DroppedOptional {'` (5 production constructors), `grep -rn '"consequence"'` (7 producer sites), `grep -rn 'problem_reason('` (4 projections pairing a validator reason with a hand-chosen property) | fixed | All five constructors, the projection, seven templates, the completion-contract sibling, and the records and generated consumers moved together; reproductions rerun against the built binaries show `Removed Parameter: /settings/legacy` with the schema's replacement and the discarded `settings`. Full gates in the Outcome |
| R4-F2.1 | `drop_invalid_optionals_with_schemas`, authored pre-validation branch: child identity, suggestion/replacement, and dropped container kept | fixed | All five constructors build through `translate.rs::dropped_optional`. `composition::schema::tests::an_authored_drop_keeps_the_nested_key_that_failed`; CLI `dry_run_dropped_optionals::an_authored_unknown_nested_key` / `an_authored_removed_nested_key` assert `property: settings`, `pointer: /settings/keeep` or `/settings/legacy`, `suggestions: ["keep"]` or `replacement: "use keep instead"`, `stage: pre_validation`, `via: frontmatter`, and a real run with one launch |
| R4-F2.2 | Same function, override branch: same typed capture | fixed | `an_override_drop_keeps_the_nested_key_that_failed` asserts the override branch keeps the same pointer, key, suggestion, and replacement |
| R4-F2.3 | `source_with_dropped_optionals`, composition branch: facts survive retry | fixed | `a_composed_drop_keeps_the_nested_key_that_failed`; CLI `a_composed_unknown_nested_key` / `a_composed_removed_nested_key` (dry-run JSON `stage: composition`, `via: frontmatter`). Seen, outside this finding: for a key problem beside a template the real run refuses where the dry run reports a drop; `pre_validate_surfaces_unknown_key_beside_a_template` pins the real-run refusal as intended, and the drop policy is not this fix's to change. The two CLI rows pin today's real-run result |
| R4-F2.4 | `options_with_dropped_optionals` (`--set`): facts kept, no invented authored site | fixed | CLI `a_callers_unknown_nested_key` / `a_callers_removed_nested_key`: `stage: composition`, `via: caller`, facts kept, no `location.line` |
| R4-F2.5 | `post_shell_validate` final drop constructor, and `drop_pointer` single-segment enclosing path | fixed | `the_shared_drop_record_keeps_a_key_problems_operands_at_the_last_stage` drives the shared helper for the post-shell stage (no document reaches that site with a key problem). `drop_pointer` reuses Darkmatter's `property_pointer` for key problems: `/settings/keeep`, `/settings/inner/keeep`, escaped `/settings/a~1b~0c`, missing `/settings/keep`; `/config/size` and `None` unchanged. The validator's did-you-mean prose is asserted not to become `replacement` |
| R4-F2.6 | `dropped_optional_diagnostic` projection: failure operands, pointer, and discarded container | fixed | **Decision:** on every dropped record `property` stays the discarded top-level value and the failure's operands travel beside it under existing names (`pointer`, `offending_properties`, `suggestions`, `replacement`). Alternative: make `property` the child pointer and add a new field for the container. Chosen because the type and constraint dropped arms, the dedupe key, and existing assertions already use `property` for the dropped value with `pointer` for the refused part, and it adds no leaf name; cost: a handler reads `pointer` for the member on a drop. Tests `a_dropped_value_names_the_member_that_failed_and_the_value_discarded` (six codes, each checked against its producer contract) and `a_dropped_value_sends_only_the_operands_its_problem_has` |
| R4-F2.7 | `parameters/unknown` template and live/dry consumers: explain the unknown child and the discarded container | fixed | Title `Unknown Parameter: /settings/keeep`; body "`/settings/keeep` is not a key the schema declares inside `settings`…", the `keep` suggestion, and "The run discarded the optional `settings` value that holds it and goes on without it." The wording applies only when `consequence == 'dropped'` with a pointer. Live and dry CLI rows plus `user_event_gallery::a_discarded_value_names_the_nested_key_that_failed` |
| R4-F2.8 | `parameters/removed` template and live/dry consumers: removed child, replacement, discarded container | fixed | Title `Removed Parameter: /settings/legacy`; body names the removed member, "The schema says to use instead: use keep instead", and the discarded `settings`. Same tests |
| R4-F2.9 | Control: same objects through `md compose` keep pointer, suggestion/replacement, source | clean | `schema_key_hints::nested_unknown_and_removed_keys_mark_their_own_lines`: `md compose` prints `Removed Parameter: /meta/old` with its replacement and `/meta/nmae` with its suggestion and never accuses `/meta`; passed with no Darkmatter producer change |
| R4-F2.10 | Control: other dropped-value code arms (type/constraint, file reference); drop policy unchanged | clean | `a_drop_locates_a_problem_inside_the_value` still gives `("config", Some("/config/size"))` and `("count", None)`; `dropped_optional_preserves_typed_verdict_and_warning`, `a_dropped_unreadable_file_reference_sends_typed_facts_its_template_words`, and the 17 earlier `dry_run_dropped_optionals` rows pass with the same drops, exit codes, and launch counts. Valid control: `a_declared_nested_key_is_kept` |
| R4-F2.11 | Sweep: a missing required child under an optional container (`settings: {}` against `settings: '{ keep: string(required) }'`) is dropped as `parameters/missing` with `property: settings`, so the message says `settings` was not given. Expected: reproduce; name the missing child and the discarded container | fixed | Reachable at composition: `settings: {}` against a required `keep` dropped as `parameters/missing` naming `settings`. Now `pointer: /settings/keep`, title `Missing Parameter: /settings/keep`, and the discarded-`settings` sentence. Tests `a_drop_points_at_the_key_a_key_problem_names` and the `parameters/missing` case of the projection test. The "before" wording was read from the old template and projection, not run |
| R4-F2.12 | Sweep: a failing file reference inside an optional object keeps `reference`/`failure` but does not publish the inner pointer it holds. Expected: reproduce; publish the pointer and name the discarded container | fixed | Reachable for a malformed reference (`settings: { source: 'https://x y' }`, `pointer: /settings/source`). `pointer` is published and declared in `parameters/missing-file`, `parameters/malformed-path`, and `system/file/not-readable`, each naming the discarded value. No document reached the missing-file or not-readable arm inside an optional object, so those two are proven at the projection with built drops |
| R4-F2.13 | Sweep: completion-contract failure (`output/invalid-value`): `problem_property` names the enclosing object for an unknown or removed key and `CompletionProblem` keeps no offending key or replacement. Expected: reproduce; send the offending key and replacement | fixed | Reproduced first: `composition::completion::tests::a_nested_key_problem_names_the_key_and_keeps_its_advice` failed with `("settings", UnknownKey, …)`. `CompletionProblem` gains `replacement`, and `problem_property` names the key (`settings.keeep`); `output/invalid-value` words "did you mean keep?" and the schema's replacement. Event test `a_completion_key_problem_names_the_key_with_its_advice` |
| R4-F2.14 | Sweep: records that omit `parameters/removed` from the dropped codes or overstate what a drop retains (the hand-kept crosswalk entry, Darkmatter and Claudine docs, repo and caller skills). Expected: corrected with the repair | fixed | Crosswalk entry `composition.optional_dropped` now lists `parameters/removed`; the dropped-code lists in Claudine's composition, sequence, and timeouts pages, the caller skill, and the repo skill include it; the "retains its original validation problem" statements in Darkmatter's user-events page and the Claudine skill now say what is kept |
| R4-F2.15 | Consumers of the changed facts: template declarations and `detail-usage`, producer contract and its proof, gallery golden, lifecycle/registration artifacts and `shipped.json`, DMLS field information. Expected: moved together and regenerated | fixed | Seven templates and two producer contracts moved together; the proof `a_dropped_optional_sends_the_problem_token_and_quotes_only_the_validator` now requires `pointer` on every code; the gallery's dropped entry matches the real producer (`property: "retries"`) and two nested-key entries were added; `just user-event-catalog --write`, root `just shipped-schemas` (only `claudine/lib/generated/globals.lifecycle.json` changed), `just publish-skills` in `claudine/`; new DMLS test `registered_error_codes::nested_event_fields::a_discarded_optional_value_declares_the_member_that_failed`. A drop is a warning and the run continues, so no lifecycle handler example applies; Claudine's composition page documents the `--dry-run --json` fields in a new section. The Simplified Schema freshness test was not run by slice (that area refuses `just test-slice`); its artifact is unchanged |
| R4-F2.16 | Found late: the crosswalk entry `composition.schema_validation` also omitted `parameters/removed` | fixed | Added in `user_events/migration.rs`; the crosswalk tests pass |
| R4-F2.17 | Found late: one validator problem holding several undeclared keys became one completion row naming only the object | fixed | One row per key (`settings.first`, `settings.second`), asserted in the completion test |

> **inventory complete:** 50 rows (9 `Found late:` rows added after it: R4-F1.25–R4-F1.31, R4-F2.16, R4-F2.17)

### Outcome

**Complete.** Elapsed: 4 h 56 min (01:59 to 06:55 PST, 2026-12-08).

Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.

No finding or child row is open. Tests still at or above 5 s are listed once, in the R1-F5 row; they are reported, not pending work.

One decision is raised for the author (`human-review-items`): the `compose` route locates an unreadable `timeout:` by reading the document again inside the error path (R4-F1.30).

Cross-OS check: required, because the work changes diagnostics text that tests compare, process-spawning tests, and five packages.

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` (Linux) | 20,152 passed, 0 failed, 10 skipped; none at or above 5 s |
| `just test --no-fail-fast` in `claudine/` (Linux) | 17,109 passed, 0 failed, 16 skipped; none at or above 5 s |
| `just lint` in `darkmatter/` and in `claudine/` | both pass |
| `just user-event-catalog --check` in `darkmatter/` | 156 templates and 170 active classifications verified |
| `just check-tier-coverage darkmatter claudine` | no stranded tests |
| `just test-l2` in `darkmatter/` | 18 + 3 + 86 passed |
| `just test-l2` in `claudine/` | 3 + 296 passed |
| `just cross-check <package> --os windows`, five packages | 14,279 + 3,292 + 2,466 + 7,984 + 7,547 passed, 0 failed; 11 slow (R1-F5) |
| `just cross-check <package> --os wsl`, five packages | 14,346 + 3,313 + 2,470 + 8,083 + 8,705 passed, 0 failed; 1 slow (R1-F5) |
| `just cross-check <package> --os macos`, five packages | 14,347 + 3,315 + 2,471 + 8,083 + 8,704 passed, 0 failed; 5 slow (R1-F5). The first `claudine-cli` leg lost its SSH connection at test 3,566 with no failure and was rerun whole |

Earlier full runs in this cycle failed on stale expectations and were rerun after each correction: one Darkmatter snapshot, one Darkmatter event-helper assertion, and six Claudine assertions (R4-F1 row). The L2 runs were on tmux; WezTerm-gated cases were not counted as executed.

## Human rulings

Ruled by the author on 2026-12-08, after four reviews in which the same two
classes returned each time. A ruling has the authority of the spec and wins
where they disagree. These rulings apply to this fix only.

The `## Repair` section above is finished work. The repair that carries out
these rulings adds its own `## Repair` section after this one, records the
rows of the earlier ledger as `already fixed` on that ledger's evidence, and
does not sweep R1-F5, R4-F1, or R4-F2 again. Its only new work is under
"Changes" below.

The `## Recurrence` section of this review was answered by that earlier
repair. Its sibling list is not scope for the rulings repair, and the
rulings repair runs no sweep of its own for it.

### Item 1

Ruling: The slow-test finding (R1-F5) is closed for this fix and is not raised
again, in any form, by a later review of it. A test at or above 5 s is listed
under a `### Reported slow tests` heading with the figures already on record.
It is never a finding here, whether the gap is the test's time, its name, a
missing measurement, or an attempt that was not made.

Why: The finding comes from the review procedure, not from this spec. Every
repair runs the suites on four operating systems, Windows scheduling puts a
different test over 5 s each time, and the next review reopens the finding
over the completeness of the record. It has been open through all four reviews
and cannot close by repair.

Changes: none in code. The repair makes no slow-test attempt and starts no
cross-OS measurement run for timing. The Windows-only Nextest group that the
earlier repair added stays as it is.

### Item 2

Ruling: Decision 3's rule that a producer which holds the source text must
retain the site is bounded by one guard. The requirement is met when the guard
passes. The guard accounts for every place that builds a located diagnostic in
Darkmatter (library, `md` CLI, DMLS) and Claudine (library, CLI): each one
either retains its captured site, or is on a named exception list with the
reason no site is retained. A site on the list is accepted behavior, not a
defect.

Why: The rule covers every located diagnostic in two packages and nothing
enumerated them, so reviews 1, 2, and 4 each found more siblings by trying new
documents (R1-F3, R2-F1, R4-F1), and the last repair found seven more after it
had declared its inventory complete. An enumerated list ends the search: a new
producer either captures or is added to the list on purpose.

Changes:

- Add the guard as an L1 test. Prefer making the constructor take either a
  captured site or a named reason for having none, so that the compiler
  enforces it; if that is larger than this repair should carry, use a source
  scan with a named exception list, starting from the scan the earlier repair
  recorded in its R4-F1 parent row. Either way the test fails when a located
  diagnostic appears that neither captures nor is listed.
- Each exception names the site and one reason, such as: the value was
  supplied and not authored; the text was rewritten after `initialize`; the
  producer is given no property identity; the code's template places no
  `::code`.
- Seed the list with what the earlier repair left file-link-only, without
  adding a capture to any of them: the initialized reread (R4-F1.10), a nested
  sequence source command (R4-F1.27), a `_loop_*` body read, a blacklisted
  lifecycle `shell` action, and a lifecycle verb error (R4-F1.29), and the
  origin-row refusals of R4-F1.31. Add every other site the inventory turns up
  that does not capture today. Do not convert listed sites in this cycle.
- Amend decision 3 in the spec with one dated sentence that the guard and its
  exception list define the requirement, and say the same in
  `darkmatter/docs/errors/user-events.md` in its own words, without naming
  this fix.

### Item 3

Ruling: The next review of this fix is a closing review. It is `ready` unless
one of these holds:

- a row of this review's `## Repair` ledgers, or a change required by these
  rulings, fails verification;
- the guard of item 2 is missing or fails, or `just test` or `just lint` fails
  in `darkmatter/` or `claudine/`;
- behavior that worked on the base branch no longer does, for an input a real
  call site, fixture, or user produces.

Nothing else is a finding in that review. It does not sweep for further
siblings of the classes in R1-F2, R1-F3, R1-F4, R2-F1, R4-F1, or R4-F2. If it
meets a located diagnostic without an excerpt, or another defect outside the
three conditions, it reports it under a `## Reported for follow-up` heading
with the input that reaches it, adds one line to `human-review-items`, and
leaves `ready` to the three conditions. This includes what the earlier repair
recorded as seen and left: the live `schema/malformed` stop when the schema
declares `"<string>": unknown` (R4-F1.4), the dry run that reports nothing for
a `shell:` task's unreadable `timeout:` (R4-F1.30), and the real run that
refuses where the dry run reports a drop (R4-F2.3).

Why: Each repair has been required to sweep beyond what its review named and
to defer nothing, so each one grew the change the next review reads (501, 184,
92, and 116 files), and a review that must find nothing in a growing change
does not finish. What remains is better scheduled as its own fix than chased
here.

Changes: none in code. A review after the closing review, if one runs, follows
the same three conditions.

## Repair

> **started at:** 2026-12-08T06:54:55-08:00

This section carries out the rulings above. The first `## Repair` section is
the record of the earlier repair and is not restated here.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F5 | Remaining slow tests lack the required bounded remediation record | already fixed | Closed by the ruling on item 1 and recorded on the first ledger's R1-F5 row. No slow-test attempt and no cross-OS timing run was made in this cycle |
| R1-F5.1–R1-F5.12 | Earlier closed groups, inventories, and controls | already fixed | First ledger, same IDs (`already fixed` there) |
| R1-F5.13a–R1-F5.13c | Windows `base_schema_end_to_end` group and its two bystanders | already fixed | First ledger, same IDs (`fixed` there). The Windows-only Nextest group is unchanged, as item 1 rules |
| R4-F1 | Schema-key and discarded-container producers still lose authored source captures | already fixed | Recorded on the first ledger's R4-F1 row; not swept again, as the rulings direct. Its boundary is now the guard of R4-H2 |
| R4-F1.1–R4-F1.10 | Reviewed capture sites | already fixed | First ledger, same IDs (`fixed` or `already fixed` there) |
| R4-F1.11–R4-F1.15 | Reviewed controls | clean | First ledger, same IDs (`clean` there) |
| R4-F1.16–R4-F1.30 | Sweep and `Found late:` capture sites | already fixed | First ledger, same IDs (`fixed` there) |
| R4-F1.31 | Origin-row refusals | clean | First ledger, same ID (`clean` there); now a named exception under R4-H2.7f |
| R4-F2 | Discarded nested values are described as undeclared or removed parent properties | already fixed | Recorded on the first ledger's R4-F2 row; not swept again |
| R4-F2.1–R4-F2.8 | Constructors, projection, and the two templates | already fixed | First ledger, same IDs (`fixed` there) |
| R4-F2.9–R4-F2.10 | Controls | clean | First ledger, same IDs (`clean` there) |
| R4-F2.11–R4-F2.17 | Sweep and `Found late:` sites | already fixed | First ledger, same IDs (`fixed` there) |
| R4-H2 | carry out ruling on item 2: one guard accounts for every place that builds a located diagnostic (high). **Class:** a located diagnostic is built in Darkmatter (library, `md` CLI, DMLS) or Claudine (library, CLI) without either a retained captured site or a named reason for having none. Scan: the first ledger's `grep -rnE 'DiagnosticSource::at\(\|DiagnosticSource \{'`, read site by site by two read-only sweeps: 38, 6, 8, 17, and 24 hits reduce to 33, 5, 6, 11, and 14 production constructions (the rest are signatures, the type's own definition, a literal `line: None`, and test code), plus constructions that scan misses (`.line =` assignments on a source, and `EventLocation { … }` and `WarningLocation { … }` literals) | fixed | One shared scan and five crate tables account for all 84 production constructions (42, 5, 7, 15, 15): 40 retained in the same item, 9 retained by a named item, 35 named exceptions, plus 8 `LinkOnly` entries for the accepted file-only refusals. `just test-slice 'test(/located_diagnostic_guard/)'`: 19 passed in `darkmatter/`, 2 passed in `claudine/`. Full gates in the Outcome |
| R4-H2.1 | The guard engine: finds every production construction of a located position (`DiagnosticSource::at(`, a `DiagnosticSource { … }` expression whose line is not literally `None`, a line assignment on a source, an `EventLocation { … }` or `WarningLocation { … }` expression) with its file and enclosing item. Expected: fails on a construction that is not accounted for, on a changed count, on a stale or duplicate entry, on an entry without a reason, and on a "captures" entry whose item holds no capture call; each failure proven on synthetic text | fixed | `darkmatter/cli/tests/common/located_diagnostic_guard.rs` (`scan`, `problems`, `assert_accounted`; entries `Captures`, `CapturedBy`, `NoSite`, `LinkOnly`), built on the existing `source_scan.rs` sanitizer. **Decision:** a source scan, not a constructor that takes a site or a reason: the capture lives on `Diagnostic.display` and not on `DiagnosticSource`, whose fields are public and which related rows, trail frames, and render conversions also use, and about 130 call sites would change. 15 self-tests on synthetic text in `darkmatter/cli/tests/l1/located_diagnostic_guard.rs` cover each form, each excluded shape (signature, definition, pattern, literal `line: None`, comment, string, `#[cfg(test)]`, `problem.line =`), and each failure (unaccounted, changed count, stale, duplicate, empty reason, `Captures` with no capture call, `CapturedBy` naming a missing item, `LinkOnly` with a missing anchor, a construction added to a listed item). **Decision:** every construction is listed with a count, capturing ones included, because a capture call in an item does not prove each arm of it. Limits, stated in the module docs: counts are per construction, not per route (`shell_source` and `ExpressionDiagnostic::at` are each reached by a capturing and a non-capturing caller and say so in their entries); deleting a `LinkOnly` entry does not fail the guard, since a file-only site is not a construction, while a changed anchor does |
| R4-H2.2 | `darkmatter/lib/src`: 33 scan constructions plus 3 line assignments and the `WarningLocation` and `EventLocation` literals. Expected: every one accounted for as capturing or as a named exception | fixed | 42 constructions: 22 `Captures`, 7 `CapturedBy`, 13 `NoSite`. Removing the `slot_record` entry failed the test with `unaccounted located diagnostic in slot_record: markdown/compose/report_diagnostics.rs:2035`; restored. The sweep's count was corrected by the scan in three places (`leaf_diagnostic` has two non-capturing arms; `inclusion_site_source` and `MemberCandidates::warnings` capture in the item). Three listed items hold the text and attach nothing (`list_record`, `slot_record`, and the CLI's `compose_baseline`); their reasons say what is published |
| R4-H2.3 | `darkmatter/cli/src`: 5 constructions. Expected: as R4-H2.2 | fixed | 5 constructions: 1 `Captures`, 1 `CapturedBy`, 3 `NoSite` (`malformed`, `compose_baseline`, `finding_diagnostic`). The literal `line: None` in `commands/frontmatter.rs` is excluded by the engine. Removing `compose_baseline` failed the test; restored |
| R4-H2.4 | `darkmatter/dmls/src`: 6 constructions plus one `EventLocation` literal. Expected: as R4-H2.2 | fixed | 7 constructions: 3 `Captures`, 4 `NoSite` (`Finding::diagnostic`, two arms of `project`, `invalid_trigger_diagnostic`). Removing one `project` entry failed with `changed count in project: entries account for 2 … found 3`; restored |
| R4-H2.5 | `claudine/lib/src`: 11 constructions plus 4 line assignments and one `EventLocation` literal. Expected: as R4-H2.2 | fixed | 15 constructions: 7 `Captures`, 8 `NoSite`, and 7 `LinkOnly`. Removing the `TriggerFindings::record` entry failed the test; restored. The per-problem line in `attach_classified` is a `NoSite` (it is published as a row location in `validation_problems`; `failure_diagnostics` attaches the site to each record it lifts) |
| R4-H2.6 | `claudine/cli/src`: 14 constructions plus the line assignments in `document_check` and `loop_control.rs`. Expected: as R4-H2.2 | fixed | 15 constructions: 7 `Captures`, 1 `CapturedBy` (`verdicts` by `Check::retain_schema_keys`), 7 `NoSite` in 6 entries, and 1 `LinkOnly`. Removing the `config_source` entry failed the test; restored |
| R4-H2.7a | Seed: the initialized reread of a dropped optional value (`run_staged_single` passes no source). Expected: on the list, reason "the text was rewritten after `initialize`", no capture added | fixed | `LinkOnly` on `commands/compose/prep.rs` `run_staged_single`, anchored on its `None` source argument. Changing the anchor failed the test; restored. No capture added |
| R4-H2.7b | Seed: a nested sequence source command (`resolve_graph_shell_approvals` publishes it with a default command location). Expected: on the list, reason "the producer is given no property identity", no capture added | fixed | `LinkOnly` on `composition/preflight.rs` `resolve_graph_shell_approvals`, anchored on its default command location. No capture added |
| R4-H2.7c | Seed: a `_loop_*` body read (`lifecycle/bindings/rename.rs`). Expected: on the list with its reason, no capture added | fixed | Three `LinkOnly` entries in `composition/lifecycle/bindings.rs`: `removed_loop_grammar` (built with no site), `reject_removed_loop_reads_in_document`, and `removed_loop_read_in_composition`. The sweep's pointer to `bindings/rename.rs` was wrong: those two sites handle retired sequence roots and are located; they are judged where they reach `typed_failure_diagnostic` and `Check::carried_position`. No capture added |
| R4-H2.7d | Seed: a blacklisted lifecycle `shell` action (`resolve_lifecycle_shell_approvals`, `lifecycle_blacklist_refusals`). Expected: on the list, no capture added | fixed | `LinkOnly` on `resolve_lifecycle_shell_approvals` (live) and `lifecycle_blacklist_refusals` (dry). The reason says a command location holds only a document command origin: the callers have the lifecycle property and discard it. No capture added |
| R4-H2.7e | Seed: a lifecycle verb error (`LifecycleUnknownVerb`). Expected: on the list, no capture added | fixed | `LinkOnly` on `composition/error/user_events/lifecycle_facts.rs` `facts`, anchored on its `LifecycleUnknownVerb` arm. Changing the anchor failed the test; restored. No capture added |
| R4-H2.7f | Seed: origin-row refusals `session/conflict`, `agent/unsupported`, `agent/missing` (`attach_classified` related rows, `push_launch_refusal`). Expected: on the list, reason "the code's template places no `::code`", no capture added | fixed | `NoSite` on `attach_classified` (live, the origins as related rows) and on `Check::push_launch_refusal` (dry); the three templates were read and place no `::code`. No capture added |
| R4-H2.8 | Spec decision 3 amended with one dated sentence that the guard and its exception list define the requirement | fixed | One sentence dated 2026-12-08 added to the last rule of decision 3 in `spec.md`; `md get` still reads the spec's frontmatter |
| R4-H2.9 | `darkmatter/docs/errors/user-events.md` says the same in its own words, without naming this fix | fixed | New section "Which producers keep the source" in `darkmatter/docs/errors/user-events.md`: the rule, the two ways to account for a construction, a flow diagram, one example entry, and how to run the test. It names no feature or fix |
| R4-H2.10 | Repo skills (`darkmatter`, `claudine`) tell a contributor that a new located diagnostic must capture or be listed | fixed | `.claude/skills/darkmatter/user-events.md` (step 4 of adding a template), `.claude/skills/darkmatter/testing.md` (the guard and its limits), `.claude/skills/claudine/SKILL.md`. No caller skill changes: a caller cannot observe the guard |
| R4-H2.11 | No listed site is converted in this cycle. Expected: the diff of the five production source trees and `darkmatter/user-events/` is byte-identical before and after (SHA-256 `6d1850a7…0e383318` of `git diff HEAD` over those paths at the start) | fixed | SHA-256 of `git diff HEAD` over the five source trees and `darkmatter/user-events/` is `6d1850a7…0e383318` after the final change, as at the start |
| R4-H2.12 | Test placement: each guard test is declared in its crate's `l1` binary, and each cross-package helper it includes is declared in `source-inputs` and spelled where CI's test-input index sees it | fixed | Five `mod located_diagnostic_guard;` lines in the `tests/l1/main.rs` files (all five crates set `autotests = false`); the engine path added to `source-inputs` of `darkmatter/lib`, `darkmatter/dmls`, `claudine/lib`, and `claudine/cli`, and spelled with `include_str!` inside each `#[test]`; `validate_source_inputs` from `scripts/ci/affected_scope.py` accepts all four manifests. `just check-tier-coverage darkmatter claudine`: none stranded. Not run to completion: the workspace test that checks each declared path is read by its declarer (`test_every_declared_source_input_is_read_by_its_declarer` was stopped by a 540 s timeout with no result); the spelling copies the existing guards' |
| R4-OS1 | Found late: the cross-OS run failed `claudine-cli::l1 lifecycle_edit_action::a_parallel_member_refuses_a_terminal_editor_before_creating_anything` on WSL. **Class:** a test compares a phrase of a wrapped message that follows a temp path of varying length. Not in the guard's class and not caused by this cycle (the file was unchanged). Expected: the assertion holds wherever the line wraps | fixed | The refusal was correct; a seven-digit process id lengthened the temp path and moved the wrap into the asserted phrase (`a parallel group` / `member has no interactive terminal`). The assertion now compares with the border and whitespace removed, as the `unwrapped` helpers of four sibling files do. Passed alone on Linux, then in the full WSL rerun of `claudine-cli` (8,706 passed). No sweep for other wrap-sensitive assertions was made: the rulings limit this cycle's new work to item 2 |

> **inventory complete:** 30 rows (1 `Found late:` row added after it: R4-OS1)

### Reported slow tests

Listed as item 1 rules, with no attempt made and no timing run started. Every
figure is from a correctness run of this cycle.

- Linux, `just test` in `darkmatter/` and in `claudine/`: none at or above 5 s.
- macOS, five packages: none at or above 5 s.
- WSL, `claudine-cli` run on its own: one,
  `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`,
  5.071 s (5.080 s on the first ledger's record).
- Windows and WSL, first pass: the two rigs ran at the same time and both were
  slow throughout, so these figures measure that load and not the tests.
  Windows recorded 6, 6, 114, 0, and 673 tests at or above 5 s for
  `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and
  `claudine-cli` (maximum 9.872 s); WSL recorded 5, 1, 59, 0, and 1,143
  (maximum 16.330 s). The same WSL `claudine-cli` package then ran alone with
  the one slow test above. Each name and time is in
  `target/slow-tests/repair5/windows-slow.txt` and `wsl-slow.txt`.

### Outcome

**Complete.** Elapsed: 2 h 20 min (06:54 to 09:15 PST, 2026-12-08).

Parent findings: 5 total = 2 fixed (R4-H2, R4-OS1) + 3 already fixed (R1-F5,
R4-F1, R4-F2) + 0 blocked + 0 unresolved + 0 disputed.

No finding or child row is open. Items 1 and 3 of the rulings require no
change in code and have no row.

Cross-OS check: required, because the work adds tests that read the file
system and touches five packages.

| Command | Result |
| --- | --- |
| `just test` in `darkmatter/` (Linux) | 20,171 passed, 0 failed, 10 skipped; none at or above 5 s |
| `just test --no-fail-fast` in `claudine/` (Linux) | 17,111 passed, 0 failed, 16 skipped; none at or above 5 s |
| `just lint` in `darkmatter/` and in `claudine/` | both pass; `claudine/` rerun after the R4-OS1 edit |
| `just user-event-catalog --check` in `darkmatter/` | 156 templates and 170 active classifications verified |
| `just check-tier-coverage darkmatter claudine` | no stranded tests |
| `just cross-check <package> --os macos`, five packages | 14,348 + 3,332 + 2,472 + 8,084 + 8,705 passed, 0 failed, none slow |
| `just cross-check <package> --os windows`, five packages | 14,280 + 3,309 + 2,467 + 7,985 + 7,548 passed, 0 failed; slow tests as reported above |
| `just cross-check <package> --os wsl`, five packages | 14,347 + 3,330 + 2,471 + 8,084 passed; `claudine-cli` 8,705 passed and 1 failed (R4-OS1), then 8,706 passed on the full rerun |

The guard tests passed on every OS. `just test-l2` was not run: this cycle
changes no production source and no terminal output. The `claudine-cli` Linux
suite and its lint ran before the R4-OS1 test edit; after it, that test was
run alone on Linux and the package in full on WSL.
