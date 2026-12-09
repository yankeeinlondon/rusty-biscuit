---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F4
      priority: high
      description: Null invocation setters disappear at child calls
      result: fixed
    - id: R2-F1
      priority: high
      description: Lifecycle prep snapshots lose supplier, fallback, and isolation metadata
      result: fixed
    - id: R2-F2
      priority: low
      description: Fallback error documentation promises a uniform error code
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-09T04:19:53-08:00"
spec: 2026-12-06-one-state-passing-rule/spec.md
implemented: true
description: "A **fix** review of `2026-12-06-one-state-passing-rule/spec.md`"
fix: 2026-12-06-one-state-passing-rule/review-2.md
previous: 2026-12-06-one-state-passing-rule/review-1.md
next: 2026-12-06-one-state-passing-rule/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-09T04:33:59-08:00"
---

# Review 2: One state passing rule

The fix is **not production ready**. Five previous findings are verified fixed. R1-F4 is partially fixed: nested sequence and group `prep` calls still discard invocation setters. Two new findings cover lost sender metadata and inaccurate error-code documentation. All repairs fit the specification and existing decisions; none requires an author ruling.

## Previous Finding Verification

The required instances below include the repair's expanded ledger, not just the original review's examples. Its 130 child rows and six parent rows total 136 rows. Review 1 is the only prior review, and it contains no human rulings. The code, assertions, and executions below are the verification evidence; the ledger's `fixed` and `clean` labels were not treated as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Root reference execution promotes parent runtime writes above child values | R1-F1.1–R1-F1.20: command admission, guards, nested/static/empty-document controls, runtime isolation, preflight seeds/reports, provider and template decisions, docs, late `with:` reads, entry-event writes, path aliases | **verified fixed** | `iterate.rs` adopts the builder's complete child layers, temporarily withholds root writes, and judges referenced guards against prepared child values. Preflight no longer extends root writes above an entered child's values. All 26 `root_runtime_writes` tests passed, along with static and empty-document controls. Read the path-alias comparison and the passive-session lifting implementation; both compare the relevant owner rather than flattening the write into every child. The unauthorized docs exception is removed. | No original instance remains. The new lifecycle snapshot failures below do not undo root-reference precedence. |
| R1-F2 — Sequence snapshots reconstruct file origins incorrectly from equal values | R1-F2.1–R1-F2.26: root/nested/group prompt preparation, mixed leaves and equal scalars, lifecycle and Darkmatter controls, fallback ownership, runtime writes, loop actions, collected inputs, all listed sequence snapshot consumers | **verified fixed** | `of_state` now uses authored structure and retained sources, including inherited mapping leaves; all listed sequence builders pass the authored map. Value-equality ownership patches are gone. The 21 supplier-origin CLI tests passed; shared-builder, lifecycle, runtime-state, collection-record, and Darkmatter controls passed. Reviewed the diagnostic-only comparisons separately from ownership decisions. | The original sequence instances are fixed. R2-F1 is a newly exposed sibling in lifecycle `prep` snapshot construction, including a regression introduced while repairing R1-F4.16; it is not a failure of the repaired equal-scalar sequence tests. |
| R1-F3 — Provider selection revives cleared or isolated state through root references | R1-F3.1–R1-F3.19: direct/nested/group/root-reference selection, preview, explicit fallbacks, masked models, advisory isolation, body calls, source explanations, review messages, call-input trace labels, existing admission distinction | **verified fixed** | `enclosing_target` and the raw enclosing fallback in passive task selection are removed. Selection consumes the prediction's folded hints. The 19 masked-provider tests and the provider prediction/task-provider slices passed, including null masks, real launch arguments, preview, inherited source labels, and body-call trace controls. The deferred advisory checks sender isolation. Reviewed the remaining inline-body route and admission distinction described by the ledger. | No original instance remains. Missing invocation transport in nested `prep` belongs to carried R1-F4. |
| R1-F4 — Null invocation setters disappear at child calls | R1-F4.1–R1-F4.27: builder, every listed handoff, root/task/group calls, prediction, preview, invocation recovery, loop/blocked/recovery contexts, null controls, docs, allegedly harmless sender-less contexts | **partially fixed** | The builder preserves null with `SourceTier::Invocation`; `from_layers` recovers it. All 13 permanent null-setter CLI tests passed, including document-loop gate, preflight-blocked, and recovery-blocked calls. Original non-null and explicit-null controls also passed. **R1-F4.27 is incorrectly marked clean:** the sender-less task context is reused by nested sequence/group document lifecycles, where `prep` is allowed. New shipped-CLI probes read `TOPIC=child` under both `topic=null` and `topic=typed`. | Carry R1-F4 below. Wire the invocation's captured layers into nested sequence/group lifecycle contexts, including their gates and catch events. |
| R1-F5 — Empty child models use a displaced inherited model at launch | R1-F5.1–R1-F5.17: prompt/proxy/prep launches, prediction, empty string/list/list-of-empty, populated/null controls, retry selection, runtime-written agent versus setter, docs/comments | **verified fixed** | The inherited-model retry is removed from both `apply_model_input` and `predict_key`. Lifecycle launch/preview regressions passed for `''`, `[]`, and `['']`; provider tests passed for normal fallbacks, retry, non-null/null controls, and invocation setters over runtime-written agents. Read both launch and prediction consumers and the revised comments/docs. | No original instance remains. |
| R1-F6 — Prompt fallback declarations bypass the shared shape contract | R1-F6.1–R1-F6.21: public preparation, direct compose/proxy/prep/task admission, all sequence routes, valid/absent/empty/null-entry controls, downstream readers, error placement | **verified fixed** | Public prompt preparation validates authored declarations through `validate_default_values`; prediction validates them too. The declaration-shape slice passed through public results and CLI wiring. Invalid whole maps and reserved names are refused before launch. Existing schema-first `parameters/invalid-type` behavior and prep-call error placement remain intact. Reviewed every listed `as_object` reader's admission invariant and the presence-only checks. | No original permissive-admission instance remains. R2-F2 corrects new docs that overstate which existing error code appears first. |

## Unblocked Findings

### R1-F4 — Null invocation setters disappear at child calls

**Authority: spec, “The rule,” item 1, and acceptance criteria 1, 2, and 11.** Invocation setters apply to every document, including returning `prep` targets, and outrank the immediate call and target frontmatter. This carried finding's defect class remains **discarding a supplied invocation input before constructing the child's layers**.

In the Claudine CLI, [run_step_task](claudine/cli/src/commands/wrap/sequence/task_run.rs:149) creates a context with `sender: None`. Contrary to the repair ledger's R1-F4.27 claim, it is also the ancestor of the contexts used by actual nested sequence and group document events. Claudine's [sequence event context](claudine/lib/src/composition/sequence/task/sequence.rs:187), its separate gate context, and the [group private context](claudine/lib/src/composition/sequence/task/group.rs:85) copy that missing sender. [CallCapture::child_inputs](claudine/lib/src/composition/lifecycle/executor.rs:315) then constructs an empty invocation. The CLI runner correctly forwards the resulting call, but the setter is already gone.

Minimal reproduction using a recording Claude provider and the existing `CliProcessFixture`:

```yaml
# root.yaml
kind: sequence
sequence:
    - { name: nested, sequence: ./sub/child.yaml }
```

```yaml
# sub/child.yaml
kind: sequence
initialize: [{ prep: ./target.md }]
sequence:
    - { name: show, shell: "echo done" }
```

```markdown
---
topic: child
default-values: {topic: fallback}
---
TOPIC={{ topic }}
```

Save the Markdown as `sub/target.md`. `claudine sequence root.yaml --claude --yolo topic=null` launches it with `TOPIC=child`, rather than `TOPIC=fallback`. With `topic=typed`, it still reads `child`, rather than `typed`. For the group variant, put the same `initialize` stack on a `group` inside `child.yaml`, with one shell leg. No special input or terminal interaction is needed.

The subinstances below refine the existing R1-F4.27 context audit; they are the required repair inventory for that still-open row.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F4.27.1 | Nested sequence `initialize` prep | `topic=null`, target authors topic and fallback | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.2 | Nested sequence `start` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.3 | Nested sequence `success` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.4 | Nested sequence `finalize` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.5 | Nested sequence loop-gate prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.6 | Group `initialize` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.7 | Group `start` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.8 | Group `success` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.9 | Group `finalize` prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.10 | Group loop-gate prep | Same | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.27.11 | Nested sequence `success` prep | `topic=typed` | `TOPIC=child` | `TOPIC=typed` |
| R1-F4.27.12 | Group `success` prep | `topic=typed` | `TOPIC=child` | `TOPIC=typed` |
| R1-F4.16 | Document-loop gate and preflight-blocked prep controls | Non-null invocation setter | Clean: `TOPIC=[typed]` | Setter wins |
| R1-F4.26 | Recovery-blocked prep control | Null setter plus retained ordinary state | Clean: fallback, color, and mood retained | Same |
| R1-F4.1–R1-F4.15, R1-F4.17–R1-F4.25 | Previously enumerated builder, ordinary handoffs, root references, prompt tasks, prediction, preview, docs and controls | Original shapes; rerun applicable permanent tests and inspect the remaining invariants | Clean for the original instances | Preserve the repaired behavior |

The normal event constructor also serves `blocked`, `failure`, and `cancelled`; there is no event-specific input builder to repair separately. The gate has a separate constructor and is tested separately above. The root container already receives `root_call_sender`; document setup/recovery now has a sender; passthrough wrapper contexts and the read-only row guard still cannot make these calls. Nested `proxy` execution uses `TaskExecution`'s separate call-layer construction, whereas synchronous `prep` uses `CallCapture` during the event. Do not infer prep correctness from a passing proxy test.

Recommended repair: install the owning scope's sender, including the retained original invocation, on nested sequence/group event and gate contexts. Reuse the existing shared input builder. Do not recover setters from the already-folded effective values, and do not add provider/model special cases to the prep runner. Coordinate this wiring with R2-F1 so the same sender carries provenance and isolation too.

### R2-F1 — Lifecycle prep snapshots lose supplier, fallback, and isolation metadata

**Authority: spec, “Where inherited file values resolve,” “Fallbacks and provider selection,” and acceptance criteria 3, 4, 5, 7, and 11.** Inherited leaves retain their supplier, a taken fallback retains fallback priority, and the sender's governing schemas decide isolation. The defect class is **rebuilding effective state as locally authored values instead of preserving its recorded sources, fallback rank, and schema authority**. This is a sibling of review 1's R1-F2 source-reconstruction finding.

Two producer families reach it. Claudine's document [loop gate](claudine/lib/src/composition/looping/engine.rs:414) calls [CallSender::holding](claudine/lib/src/composition/child_inputs.rs:577), which keeps the invocation and isolation but replaces the snapshot with `DocumentInputSnapshot::new`. Every carried value becomes local document state, and received defaults disappear. Nested sequence/group prep reaches the sender-less [capture branch](claudine/lib/src/composition/lifecycle/executor.rs:317), which makes the same source assumption and retains only baseline/registered isolation. The latter also causes R1-F4's missing invocation inputs.

File-origin reproduction:

```markdown
---
brief: ./spec.md
initialize: [{proxy: ./sub/loop.md}]
---
Router
```

Save that as `router.md`, and save this as `sub/loop.md`:

```markdown
---
loop:
    until: "true"
    gate: [{prep: ./leaf.md}]
---
Loop
```

`sub/leaf.md` first declares the inherited string as a file:

```markdown
---
$schema: {brief: file}
---
::file {{ brief }}
```

Put `ROOT-SPEC` in `spec.md` and `CHILD-SPEC` in `sub/spec.md`. With recording providers, `claudine compose router.md --claude --yolo` launches `Loop`, then **`CHILD-SPEC`**. It must launch `ROOT-SPEC`. Changing only the loop call from `gate` to `start` or `success` reads the correct root file.

The lost rank also affects ordinary defaults. Let the router declare `default-values: {topic: parent-default}`. Have the loop gate prep `middle.md`, which declares `default-values: {topic: middle-default}` and, in `initialize`, preps a leaf reading `topic`. The leaf reads **`parent-default`**. It must read `middle-default`, the nearest sender's declared fallback. The same chain through `start` reads `middle-default`. Child-authored `topic: child` still wins in both variants; that passing control alone does not test fallback rank.

For nested containers, use the root/child layout from R1-F4, put `brief: ./spec.md` on the root, and prep the typed-file leaf from `child.yaml` or its group. The child context reads `CHILD-SPEC` in every event tested. For isolation, have `child.yaml` author `topic: private` and `$schema: {topic: 'string(isolated)'}`, then prep a target with `default-values: {topic: fallback}`. Both sequence and group events pass **`private`** instead of withholding it and allowing `fallback`.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Document-loop gate, entered by proxy | Inherited scalar file; child-null variant; first-hop `with.brief` variant | All read `CHILD-SPEC` | All read `ROOT-SPEC` |
| R2-F1.2 | Document-loop gate, merged mapping | Root supplies `inputs.spec`; loop authors `inputs.notes` | `CHILD-SPEC` and `CHILD-NOTES` | `ROOT-SPEC` and `CHILD-NOTES` |
| R2-F1.3 | Document-loop gate, inherited fallback file | Root declares `default-values.brief` | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.4 | Document-loop gate → middle prep → leaf | Competing parent/middle fallback declarations | `parent-default` | `middle-default` |
| R2-F1.5 | Loop entered by returning prep | Same scalar collision fixture | `CHILD-SPEC`; caller then returns | `ROOT-SPEC`; caller returns |
| R2-F1.6 | Loop gate preps a YAML sequence whose task calls the typed leaf | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.7 | Nested sequence `initialize` prep | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.8 | Nested sequence `start` prep | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.9 | Nested sequence `success` prep | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.10 | Nested sequence `finalize` prep | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.11 | Nested sequence loop-gate prep | Same scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.12 | Group `initialize` prep | Same scalar, inside the referenced child | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.13 | Group `start` prep | Same | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.14 | Group `success` prep | Same | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.15 | Group `finalize` prep | Same | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.16 | Group loop-gate prep | Same | `CHILD-SPEC` | `ROOT-SPEC` |
| R2-F1.17 | Nested sequence prep isolation decision | Child's governing schema isolates authored `topic`; target has fallback | `private` reaches target | Target reads `fallback` |
| R2-F1.18 | Group prep isolation decision | Same sender declaration, group in that document | `private` reaches target | Target reads `fallback` |
| R2-F1.19 | Nested sequence prep → middle prep → leaf | Competing fallback declarations as above | `parent-default` | `middle-default` |
| R2-F1.20 | Group prep → middle prep → leaf | Same | `parent-default` | `middle-default` |
| R2-F1.21 | Document-loop `start`/`success` prep controls | Same inherited scalar collision | Clean: `ROOT-SPEC` | Root supplier |
| R2-F1.22 | Document-loop `start` fallback-chain control | Same parent/middle declarations | Clean: `middle-default` | Nearest declaration |
| R2-F1.23 | Loop-gate authored and runtime-write controls | Loop authors or writes `brief: ./spec.md` | Clean: `CHILD-SPEC` | Loop becomes supplier |
| R2-F1.24 | Loop-gate explicit-call control | `with: {brief: ../spec.md}` written in loop document | Clean: `ROOT-SPEC` | Explicit relative path resolves beside call |
| R2-F1.25 | Loop-gate invocation control | `brief=./spec.md` from launch directory | Clean: `ROOT-SPEC` | Invocation keeps launch origin |
| R2-F1.26 | Loop-gate target-authored control | Target authors `topic: child` | Clean: `child` | Authored value wins |
| R2-F1.27 | Sequence root/nested/group ordinary prompt calls | Permanent supplier-origin regressions, same colliding files and mixed leaves | Clean: 21 tests pass | Retained sources per leaf |
| R2-F1.28 | Ordinary proxy/prep and shared-builder controls | Permanent lifecycle chains and public mixed-mapping/file tests | Clean in the 164-test slice | Retained supplier and fallback rank |
| R2-F1.29 | Root-container event capture | Source invariant: CLI installs `root_call_sender`, which takes authored map, received layers, governing isolation, and invocation; unlike nested callbacks it does not enter the sender-less fallback | Clean for this construction defect | Preserve that snapshot |
| R2-F1.30 | Prep target dispatch and later file/default/isolation decisions | CLI forwards `call.inputs` unchanged to direct, inline, or sequence entry; direct and sequence target runs reproduced above | Capture has already assigned the wrong inputs; downstream preparation consumes them | Correct the producer rather than patch each consumer |

The sweep followed sources into file resolution, fallback selection across the next call, and schema isolation, rather than stopping at the snapshot constructor. A sequence/group's ordinary and catch events share the context constructor; its gate is a separate site. `holding` has one production caller, the document-loop gate. The other production `DocumentInputSnapshot::new` fallback is the sender-less capture branch; the recovery-before-first-read branch deliberately holds an empty snapshot and preserves the invocation. No additional local snapshot-replacement family was found.

Recommended repair: retain the prepared/lexical sender's winner map, defaults, and isolation when forming event state; replace only values actually written by the current scope. For loop gates, carry the relevant prepared sender alongside the pass result if necessary, then apply known loop/runtime writes with their source. For nested sequence/group prep, provide the owning scope's real sender rather than inheriting the legacy task context's `None`. The existing snapshot, invocation, and runtime-source types already represent these facts; no new path syntax or escaping layer is needed. Add focused public-result tests and a few CLI wiring cases, preserving the passing controls above.

### R2-F2 — Fallback error documentation promises a uniform error code

**Authority: defect in the newly edited documentation for a realistic malformed declaration.** The Claudine [frontmatter reference](claudine/docs/topics/frontmatter-properties.md:43) and [caller skill source](claudine/docs/use-skills/use-claudine/composition.md:195) say that a whole null, list, or scalar on any document is refused as `sequence/invalid-type`. Direct composition of `default-values: [west]` instead reports **`parameters/invalid-type`**, at `/default-values`, before the common declaration validator runs. The permanent CLI test `sequence_schema::declaration_shapes::a_list_default_values_in_a_composed_prompt_is_refused_where_it_is_written` asserts precisely that behavior and passed in this review. The next paragraph in the reference tells authors to distinguish failures by code and reason, making the inaccurate guarantee relevant to error handlers.

Narrow the two unconditional claims to include schema-first `parameters/invalid-type` and its `type_mismatch` reason. The sequence guide's declaration discussion and repo skill should likewise distinguish the shared grammar validator's codes from a schema refusal that can appear first; sequence tests already show both diagnostics for scalar/list task declarations. Keep existing error behavior. This is a documentation repair, not a request to standardize or rename public error codes. Republish the affected caller skill and inspect its composed text.

## Blocked Findings

None. No decision requires stopping for the author, and there are no post-cycle human-review items.

## Recurrence

- **R1-F4 repeats review-1.md, R1-F4.** This is an unchanged required context-audit instance, not a regression in the fixed builder. The repair's R1-F4.27 row dismissed the sender-less task stack because legacy task-stage actions themselves admit no prep. It did not follow that context into nested sequence/group document event and gate constructors, where prep is supported. Those consumers are swept above, including non-null setters and the separate gate constructors.
- **R2-F1 repeats the source-reconstruction class of review-1.md, R1-F2.** The original equal-value and mixed-leaf sequence instances are fixed. The new `CallSender::holding` path introduced by the repair of R1-F4.16 discards the metadata again at document-loop gates. Sender-less nested sequence/group prep is a sibling the earlier lifecycle sweep missed. The sweep needed to include event-time capture after each container boundary, not only ordinary task prompt preparation and proxy launches. The current review follows the lost metadata into file selection, fallback precedence, and sender isolation.
- R2-F2 is a new documentation mismatch. The implementation's existing error-code choice is accepted; only the stronger description needs repair.

These requirements have a finite boundary: retain existing sender metadata at the enumerated lifecycle producers. No synthetic escaping/protection mechanism or new syntax is proposed.

## Input robustness matrix

The shared declaration validator is now used at public prompt preparation and sequence admission. Invalid whole declarations must produce a typed, located refusal before that document launches. Exceptions: omission and `{}` supply nothing; null entries in a valid mapping supply no fallback. Mapping values remain data until a receiving schema judges them.

The rerun public matrix covers absent, explicit whole null, scalar/list whole-type errors, empty mapping, null entry, valid control, and reserved keys. The receiver-schema matrix covers mixed/all-invalid typed lists and the empty-list control. CLI wiring covers direct composition, proxy, prep, prompt tasks, and sequence declaration routes, asserting locations and no launch on refusal. Its direct-compose list test also establishes R2-F2's documentation mismatch.

Inspected `as_object`, `unwrap_or_default`, `.ok()`, and null-filter uses in the builder, preparation, sequence caller/default readers, and provider prediction. The remaining declaration accessors operate on admitted maps, while selection-only probes return no prediction on preparation failure and do not authorize launch. No new permissive shape-acceptance failure was established. The snapshot errors above lose already-admitted input metadata; they are not additional field-shape validators.

No JSON/YAML loader changed in this repair. Duplicate keys, trailing content, and format-specific syntax remain with the existing loaders; multiplying those tests per field would not test the changed code.

## Verification and acceptance coverage

Reviewed the spec and plan, the entire previous review and repair ledger, implementation log, original implementation boundaries, current repair diff, relevant caller/consumer code, docs, skills, test targets, and tier registration. No spec content or frontmatter was edited. The previous review's `next` was added without changing its implementation claims.

Executed on Linux:

| Check | Result |
| --- | --- |
| Claudine slice: null setters, masked providers, supplier origins, root runtime writes | 79 passed |
| Claudine slice: lifecycle handoff state, child-input agreement, public builder, declaration shapes | 164 passed |
| Claudine slice: task providers, provider prediction, runtime state | 162 passed |
| Claudine slice: static/empty referenced-document controls and collected-record identity | 7 passed |
| Darkmatter slice: `inherited_frontmatter::` | 14 passed |
| Temporary CLI probes using existing recording-provider fixtures | Reproduced R1-F4 and R2-F1 and the clean controls listed above; source additions removed afterward |
| `just check-tier-coverage claudine` and `darkmatter` | Both passed; zero stranded tests |
| `git diff --check` | Passed |

The permanent-test total is **426 passed**; none reached five seconds. The CLI probes also stayed below five seconds. Two initial gate-setter probes accidentally authored a boolean condition; their expected admission refusal was excluded from findings, the condition was corrected to a string, and the calls were rerun. The mixed-map probe's actual prompt explicitly showed `CHILD-SPEC` and `CHILD-NOTES`; its failure was not inferred merely from whitespace differences.

The temporary probes used the declared L1 binary, hermetic fixture homes/directories, and recording providers. They used no live prompts, external provider, terminal window, or OS keyboard input. The permanent new test modules are declared in `cli/tests/l1/main.rs` with the applicable `test-fixtures` feature enabled by the canonical recipe. The public matrix remains registered in the library preflight tests.

| Spec requirement | Appropriate verification level and evidence | Assessment |
| --- | --- | --- |
| 1: router inheritance, dispatch paths, returning prep | L1 recording-provider launches and public capture results | Ordinary paths pass; nested container prep still loses setters/metadata |
| 2: precedence, child null, mappings/lists, explicit null | L1 public preparation and CLI launches | Original merge fixes pass; R1-F4 remains |
| 3: sender-only isolation and lexical bindings | L1 schema/input and CLI fixtures | Ordinary calls pass; nested sequence/group prep leaks isolated topic under R2-F1 |
| 4–5: chains, original file suppliers, resolved literal data | L1 colliding-file fixtures and recording prompts | Original sequence/lifecycle controls pass; loop/container prep fails under R2-F1 |
| 6: retained inputs through reread, retry, resume, loops; no file mutation | L1 recorded prompts and filesystem assertions | Existing regressions pass; gate-time reconstruction still loses retained metadata |
| 7: fallbacks, provider/model at launch and preview | L1 launch argv, public prediction, passive reports | Original provider/model fixes pass; chained prep fallback rank fails |
| 8: inline/extracted parity and direct row paths | L1 paired fixtures and supplier-origin tests | Original root/nested prompt cases pass; container lifecycle calls need the same retained sender |
| 9: preview/preflight/execution agreement; passive no-dispatch | L1 public checks and CLI report/launch pairs | Focused agreement tests pass. Passive checks intentionally do not execute lifecycle prep, so they cannot prove these runtime captures |
| 10: suites, terminal stream ownership, docs/prompts | L1 for state; L2 for real-terminal stream ownership | Repair ledger records full Linux suites/lint. Implementation log records required tmux L2: 15 stream-capture tests passed, including the extended inherited-output ownership test; not rerun solely to duplicate unchanged terminal evidence. Docs need R2-F2 |
| 11: one builder, no alternate merge/filter rules | Source audit plus L1 boundary tests | Shared builder and Darkmatter merge remain; some lifecycle producers supply an incomplete sender |

This change introduces no keyboard-encoding or mouse behavior requiring Level 3. Cross-OS evidence is not a readiness gate for this review. Existing full-suite, lint, prompt-publication, and focus-safe terminal results were read as recorded evidence; the focused reruns above independently checked the repaired contracts. No production code was changed by the review.

### Reported slow tests

No review-run test reached five seconds on Linux. The following repeats prior measurements as reported, not as new findings. Unknown per-test figures remain explicitly unknown; they do not reopen the repair cycle.

| Test or group | OS | Reported before/after and isolated/package times | Recorded attempts/status |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | Among 634 overlapping slow cases; 6.22 s in separate package run; individual time absent | Separated rigs and reran sequentially; no code edit recorded |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | 7.3 s overlapping; 4.9 s alone; 5.7 s package; final 5.80 s | Contention measurements and separate rig runs |
| `dry_run_body_mode::rejected_standalone_task_group_does_not_register` | Windows | 6.8 s overlapping; 5.3 s alone; 5.0 s package; final 5.22 s | Same |
| `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | Windows | 8.4 s overlapping; 5.5 s alone/package; final 5.48 s | Same |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | 7.0 s overlapping; 5.4 s alone; 5.3 s package; final 5.36 s | Same |
| `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | 6.1 s overlapping; 4.6 s alone; 5.2 s package; not among final five | Measurement recorded |
| 85 CLI tests, names not supplied in review 1 | WSL2 | 1096 overlapping slow cases reduced to 85; slowest 12 at 7.4–11.8 s package and 2.0–4.5 s serially | Representative isolation, then sequential rig runs |
| `dry_run_root_probe::body_then_prompt_nonzero` / `body_then_prompt_fails_at_the_body` | WSL2 / Windows | 13.0 s overlapping to 3.98 s alone / 17.4 s module to 4.56 s alone | Representative contention measurements |
| New `root_runtime_writes` tests; `a_preflight_report_names_an_inherited_root_write_as_the_write` | Windows | Group 2.4–10.3 s package; named test 5.25 s alone. After idle-rig measurement: group 1.16–4.71 s, named test 3.74 s alone; module 8.8 s | Attempt 1: idle measurements. Attempt 2 for the shared new-test group: split supplier-origin live/dry cases without dropping assertions. No idle-rig case remained at five seconds |
| New `sequence_supplier_origin` cases | Windows | 3.6–5.5 s before; 1.33–2.58 s afterward; separate full-package after figures not supplied | Same two attempts; 11 cases split into 19 tests at that stage |
| Overlapping final repair runs: CLI/library and Darkmatter groups | Windows / WSL2 | Windows CLI 684/7699; WSL CLI 939/8996; WSL library 18/8191; Windows Darkmatter 5/14304; WSL Darkmatter 1/14371 slow. Individual names/times absent from the review record, reported in rig timing logs | Previously reported contention; no Linux/macOS slow case. These counts are not independent evidence of a newly slow local test |

The earlier catalog-template and early-catch multi-entry tests were split and recorded below five seconds afterward. The shared-type baseline was 6.0/5.8 s on overlapping WSL runs and below five separately. The records lack full per-test measurements for some groups; that limitation is reported here and is not a finding or a request for another performance cycle.

## Implementation-record correction

Corrected the overbroad Phase 3 claim in `implementation-log.md` that lifecycle calls already all follow the shared rule, and added a dated note with the file-origin, fallback, isolation, and setter reproductions. The transport is shared; these particular producers still supply incomplete snapshots. That factual correction is separate from the code findings and creates no human-review item. The earlier review's ledger claims remain intact for the verification table above to assess.

## Repair

> **started at:** 2026-12-09T04:33:59-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F4 | Null invocation setters disappear at child calls. Class: a lifecycle stack that can make a call is given no sender, so the call is built from an empty invocation instead of the run's captured setters. Sweep: `rg -n "sender: \|\.sender\b\|CallSender"` (about 60 hits, non-test) plus `rg -n "StackExecutionContext \{\|\.\.self\.stack"` (46 hits) | fixed | Every required child row below is fixed or clean. Nested sequences get their own sender (`own_sender`, `lib/src/composition/sequence/task/sequence.rs`) on the event, gate, and child stacks. Groups get their declaring scope's sender (`TaskExecution::scope_sender`, `task/mod.rs`, installed on the private stack in `group.rs`). Both are built by one helper, `caller_values::Sender::call_sender`, which `root_call_sender` now uses too. The invocation is recovered from the scope's received layers (`InvocationInputLayers::from_layers`), not from folded values. |
| R1-F4.27.1 | Nested sequence `initialize` prep, `topic=null`, target authors topic and fallback: `TOPIC=fallback` | fixed | `container_prep_state::setters::sequence_initialize_null` asserts `TOPIC=[fallback]`; before the fix it read `TOPIC=[child]`. |
| R1-F4.27.2 | Nested sequence `start` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::sequence_start_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.3 | Nested sequence `success` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::sequence_success_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.4 | Nested sequence `finalize` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::sequence_finalize_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.5 | Nested sequence loop-gate prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::sequence_gate_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.6 | Group `initialize` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::group_initialize_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.7 | Group `start` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::group_start_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.8 | Group `success` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::group_success_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.9 | Group `finalize` prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::group_finalize_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.10 | Group loop-gate prep, same: `TOPIC=fallback` | fixed | `container_prep_state::setters::group_gate_null` → `TOPIC=[fallback]`; failed before the fix. |
| R1-F4.27.11 | Nested sequence `success` prep, `topic=typed`: `TOPIC=typed` | fixed | `container_prep_state::setters::sequence_success_typed` → `TOPIC=[typed]`. |
| R1-F4.27.12 | Group `success` prep, `topic=typed`: `TOPIC=typed` | fixed | `container_prep_state::setters::group_success_typed` → `TOPIC=[typed]`. |
| R1-F4.27.13 | Sweep: sequence task's own setup/teardown/side-effect stacks run on `run_step_task`'s context (`task_run.rs:149`, `sender: None`); a `prep` there must keep the setter | clean | A sequence task's only authored stack on that context is `side_effect:`. Darkmatter refuses any directive there (`NotSideEffect`, `darkmatter/lib/src/lifecycle/executor.rs`), and task `setup:`/`teardown:` are removed grammar. `container_prep_state::a_task_side_effect_cannot_prep` shows `side_effect: { prep: … }` exits non-zero, names `side_effect`, and launches nothing. `run_step_task` keeps `sender: None`; the rule is documented on `StackExecutionContext::sender`. |
| R1-F4.27.14 | Sweep: nested sequence child stack (`sequence.rs` child loop) — its child tasks' setup/teardown and child groups must carry the nested container's sender, not the outer one or none | fixed | The nested child stack now carries `own_sender` (`sequence.rs`). No child stack runs a call capture directly. Child groups install their own scope sender, which the `group_*` rows exercise inside `child.yaml`. |
| R1-F4.27.15 | Sweep: group member stacks (`group.rs` serial and parallel legs, which inherit the prep runner) must carry the group's declaring-scope sender | fixed | Group member, parallel-leg, and gate stacks derive from the private stack carrying `scope_sender`. Covered by the `setters::group_*` and `senders::group_*` rows. |
| R1-F4.27.16 | Sweep: nested `blocked`/`failure` events share the event constructor of R1-F4.27.1–4 (`cancelled` admits no prep): setter kept | fixed | `container_prep_state::setters::sequence_failure_null` and `group_failure_null` → `TOPIC=[fallback]`. `blocked` shares the same event constructor; `cancelled` admits no prep. |
| R1-F4.16 | Control: document-loop gate and preflight-blocked prep with non-null setter: setter wins | clean | `null_invocation_setter::a_loop_gate_prep_target_reads_the_invocations_setter` and `a_preflight_blocked_prep_target_reads_the_invocations_setter` pass. The loop gate now uses the pass's prepared sender, which carries the same invocation layers. |
| R1-F4.26 | Control: recovery-blocked prep, null setter plus retained ordinary state: fallback, color, mood retained | clean | Both `null_invocation_setter::a_recovery_blocked_prep_target_*` tests pass. |
| R1-F4.1–R1-F4.15, R1-F4.17–R1-F4.25 | Controls: builder, ordinary handoffs, root references, prompt tasks, prediction, preview, docs; preserve repaired behavior | clean | Slices pass: `null_invocation_setter`, `sequence_supplier_origin`, `lifecycle_handoff_state`, `container_prep_state` (136 together); `sequence_masked_providers` (19); `sequence_referenced_state` (225); lib `child_inputs` (27). The full L1 suite also passes. |
| R1-F4.28 | Sweep: proxy recovery view before a target's first read (`loop_control.rs` `recovery_failure_view`) builds an empty snapshot with the invocation's layers: setter kept, no folded values to lose | clean | Invariant: `recovery_failure_view` (`cli/src/commands/wrap/harness_orch/loop_control.rs`) builds an empty snapshot only while `prompt_state.sender` is `None`, i.e. before a proxy target's first read. It takes `InvocationInputLayers::from_layers(&prompt_state.input_layers)`, so the setter is kept and no folded values exist to lose. No dedicated test. |
| R2-F1 | Lifecycle prep snapshots lose supplier, fallback, and isolation metadata. Class: effective state already folded from its layers is rebuilt as a document's own authored values, discarding each value's recorded source, fallback rank, and governing-schema isolation. Sweep: `rg -n "DocumentInputSnapshot::new\|CallSender::(new\|holding\|from_prepared\|from_bootstrap)\|root_call_sender\|with_registered_sequence_contract"` (27 hits) | fixed | Every required child row is fixed or clean. The loop gate now sends with the pass's own prepared sender (`LoopIterationOutput::sender` / `LoopPassPreparation::sender`, set in `publish_pass_preparation` and `compose/prep.rs`; used at `looping/engine.rs`). Loop-control state is one of that preparation's layers, and `CallCapture` layers newer runtime and stack writes. `CallSender::holding` is removed, as it had no other caller. Nested sequence and group senders come from the shared helper described under R1-F4, built from the scope's authored map, received layers, and governing isolation. |
| R2-F1.1 | Document-loop gate entered by proxy, inherited scalar file (also child-null and first-hop `with.brief` variants): `ROOT-SPEC` | fixed | `container_prep_state::document_loop::gate_scalar`, `gate_child_null`, `gate_first_hop_with` → `ROOT-SPEC`; all read `CHILD-SPEC` before the fix. |
| R2-F1.2 | Document-loop gate, merged mapping: `ROOT-SPEC` and `CHILD-NOTES` | fixed | `container_prep_state::document_loop::gate_merged_mapping` → prompt holds `ROOT-SPEC` and `CHILD-NOTES`. |
| R2-F1.3 | Document-loop gate, inherited fallback file: `ROOT-SPEC` | fixed | `container_prep_state::document_loop::gate_inherited_fallback` → `ROOT-SPEC`. |
| R2-F1.4 | Document-loop gate → middle prep → leaf, competing fallbacks: `middle-default` | fixed | `container_prep_state::document_loop::gate_fallback_chain` → `TOPIC=[middle-default]`; read `parent-default` before the fix. |
| R2-F1.5 | Loop entered by returning prep, scalar collision: `ROOT-SPEC`, caller returns | fixed | `container_prep_state::document_loop::gate_entered_by_prep` → `["Loop","ROOT-SPEC","Router"]`: the caller returns. |
| R2-F1.6 | Loop gate preps a YAML sequence whose task calls the typed leaf: `ROOT-SPEC` | fixed | `container_prep_state::document_loop::gate_preps_a_sequence` → `ROOT-SPEC`. |
| R2-F1.7 | Nested sequence `initialize` prep, scalar collision: `ROOT-SPEC` | fixed | `container_prep_state::senders::sequence_initialize_supplier` → `ROOT-SPEC`. |
| R2-F1.8 | Nested sequence `start` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::sequence_start_supplier` → `ROOT-SPEC`. |
| R2-F1.9 | Nested sequence `success` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::sequence_success_supplier` → `ROOT-SPEC`. |
| R2-F1.10 | Nested sequence `finalize` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::sequence_finalize_supplier` → `ROOT-SPEC`. |
| R2-F1.11 | Nested sequence loop-gate prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::sequence_gate_supplier` → `ROOT-SPEC`. |
| R2-F1.12 | Group `initialize` prep in referenced child: `ROOT-SPEC` | fixed | `container_prep_state::senders::group_initialize_supplier` → `ROOT-SPEC`. |
| R2-F1.13 | Group `start` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::group_start_supplier` → `ROOT-SPEC`. |
| R2-F1.14 | Group `success` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::group_success_supplier` → `ROOT-SPEC`. |
| R2-F1.15 | Group `finalize` prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::group_finalize_supplier` → `ROOT-SPEC`. |
| R2-F1.16 | Group loop-gate prep: `ROOT-SPEC` | fixed | `container_prep_state::senders::group_gate_supplier` → `ROOT-SPEC`. |
| R2-F1.17 | Nested sequence prep isolation: child's schema isolates authored `topic`: target reads `fallback` | fixed | `container_prep_state::senders::sequence_start_isolation` → `TOPIC=[fallback]`; read `private` before the fix. Tested at `start`; every event and the gate use the same sender. |
| R2-F1.18 | Group prep isolation, same declaration: target reads `fallback` | fixed | `container_prep_state::senders::group_start_isolation` → `TOPIC=[fallback]`; read `private` before the fix. |
| R2-F1.19 | Nested sequence prep → middle prep → leaf: `middle-default` | fixed | `container_prep_state::senders::sequence_start_fallback_chain` → `middle-default`. |
| R2-F1.20 | Group prep → middle prep → leaf: `middle-default` | fixed | `container_prep_state::senders::group_start_fallback_chain` → `middle-default`. |
| R2-F1.21 | Control: document-loop `start`/`success` prep: `ROOT-SPEC` | clean | `container_prep_state::document_loop::start_control`, `success_control` → `ROOT-SPEC`. |
| R2-F1.22 | Control: document-loop `start` fallback chain: `middle-default` | clean | `container_prep_state::document_loop::start_fallback_chain_control` → `middle-default`. |
| R2-F1.23 | Control: loop-gate authored and runtime-write `brief`: `CHILD-SPEC` | clean | `container_prep_state::document_loop::gate_loop_authored_control`, `gate_runtime_write_control` → `CHILD-SPEC`. |
| R2-F1.24 | Control: loop-gate explicit `with: {brief: ../spec.md}`: `ROOT-SPEC` | clean | `container_prep_state::document_loop::gate_explicit_with_control` → `ROOT-SPEC`. |
| R2-F1.25 | Control: loop-gate invocation `brief=./spec.md`: `ROOT-SPEC` | clean | `container_prep_state::document_loop::gate_invocation_control` (`brief=./spec.md`) → `ROOT-SPEC`. |
| R2-F1.26 | Control: loop-gate target-authored `topic: child`: `child` | clean | `container_prep_state::document_loop::gate_target_authored_control` → `TOPIC=[child]`. |
| R2-F1.27 | Control: sequence root/nested/group ordinary prompt calls: 21 supplier-origin tests pass | clean | All `sequence_supplier_origin::` tests pass. |
| R2-F1.28 | Control: ordinary proxy/prep and shared-builder slice | clean | `lifecycle_handoff_state::` and lib `child_inputs` (27) pass. |
| R2-F1.29 | Control: root-container event capture uses `root_call_sender` | clean | `root_call_sender` (`lib/src/composition/sequence/document.rs`) now delegates to the shared `Sender::call_sender` with the same inputs. Root slices and the full suite pass. |
| R2-F1.30 | Consumer: prep target dispatch forwards `call.inputs`; repair the producer, not consumers | clean | Consumer unchanged; the producers were corrected, and the fixed rows above observe the target's launched prompt through the unchanged dispatch. |
| R2-F1.31 | Sweep: sequence task setup/teardown/side-effect stack sender (`task_run.rs:149`): sender is the step's prepared document | clean | Same contract as R1-F4.27.13: no call can be authored on that stack. |
| R2-F1.32 | Sweep: nested sequence child stack and group member stacks carry the owning scope's snapshot (sources, fallbacks, isolation) | fixed | See R1-F4.27.14 and R1-F4.27.15, plus the `senders::group_*` and isolation rows. |
| R2-F1.33 | Sweep: `CallCapture::child_inputs` sender-less fallback (`executor.rs`) — after the producers are fixed, which contexts still reach it | clean | Remaining sender-less contexts make no lifecycle call: the task `side_effect:` stack (refused), passthrough wrappers (`wrapper_stages.rs`, `overlay.rs`; no lifecycle), the read-only row guard (`task_run.rs`), and unit tests. The fallback stays for them and is documented at `CallCapture::child_inputs` and on `StackExecutionContext::sender`. |
| R2-F2 | Fallback error documentation promises a uniform error code. Class: documentation states one error code for a malformed `default-values` declaration when a schema check can refuse it first with another code. Sweep: `rg -n "sequence/invalid-type" claudine/docs .claude/skills/claudine` (16 hits) | fixed | Every site now states the code split. The shipped prompt schema types `default-values` as `null | object`, so a list or scalar can be refused first as `parameters/invalid-type` (`type_mismatch`) at `/default-values`. That happens on a directly composed prompt, and on a sequence file's task row, where pre-flight reports both codes. A `null` is always `sequence/invalid-type`. Handlers are told to match either code. Error behavior is unchanged. |
| R2-F2.1 | `claudine/docs/topics/frontmatter-properties.md` declaration-shape paragraph and example block | fixed | `claudine/docs/topics/frontmatter-properties.md`: new paragraph on the second code, an example line for `[west]`, and the handler paragraph names `type_mismatch` with a `failure:` example matching both codes. Evidence: `sequence_schema::declaration_shapes::a_list_default_values_in_a_composed_prompt_is_refused_where_it_is_written`. |
| R2-F2.2 | Caller skill source `claudine/docs/use-skills/use-claudine/composition.md` | fixed | `claudine/docs/use-skills/use-claudine/composition.md`: states the schema-first `parameters/invalid-type` (`type_mismatch`) case and that `null` is always `sequence/invalid-type`; no braces added. |
| R2-F2.3 | Sequence guide `claudine/docs/topics/flow-control/sequences.md` declaration paragraph | fixed | `claudine/docs/topics/flow-control/sequences.md`: the declaration paragraph names the reason token and the task-row double report at `/sequence/0/default-values`. Evidence: lib tests `list_default_values_are_refused_at_the_option` and `scalar_default_values_are_refused_at_the_option` (`preflight/tests/declaration_shapes.rs`). |
| R2-F2.4 | Repo skill `.claude/skills/claudine/SKILL.md` `default-values` declaration sentence | fixed | `.claude/skills/claudine/SKILL.md`: the declaration sentence now separates the shared validator's codes from the schema refusal and says which route reports which. |
| R2-F2.5 | CLI reference remedy table `claudine/docs/cli/sequence.md` row for `default-values` | fixed | `claudine/docs/cli/sequence.md`: added a remedy row for `parameters/invalid-type` at `/sequence/N/default-values`. |
| R2-F2.6 | Republish `use-claudine` with `just publish-skills` and inspect composed text | fixed | `just publish-skills` (claudine) printed `published use-claudine`. The composed `~/.claude/skills/use-claudine/composition.md` carries the new passage verbatim. |
| R2-F2.7 | Found late: `claudine/docs/topics/flow-control/flow-control-reference.md` non-mapping declaration sentence | clean | It says a non-mapping declaration refuses the document before launch and names no code, so it is accurate. |

> **inventory complete:** 62 rows

### Outcome

**Complete.** Elapsed: 2026-12-09T04:33:59-08:00 to 05:14 (about 40 minutes).

Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

Final verification, on Linux, run after the last change with no subagent active:

| Command | Result |
| --- | --- |
| `just test` (claudine) | 17563 passed, 16 skipped; none at or above 5.0 s |
| `just lint` (claudine) | passed |
| `just check-tier-coverage claudine` | passed; 0 stranded |
| `git diff --check` | passed |

No cross-OS check was required. The repair changes which in-memory sender a lifecycle call receives. It does not change path manipulation, process spawning, terminal output, compared diagnostic text, or OS-specific code, and its blast radius is `claudine` and `claudine-cli`. Darkmatter source is unchanged.
