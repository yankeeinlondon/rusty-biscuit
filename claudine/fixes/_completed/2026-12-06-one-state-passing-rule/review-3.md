---
$schema: feature-review.yaml
ready: false
findings:
    - id: R3-F1
      priority: high
      description: Container proxies construct child inputs using the wrong document scope
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-09T05:13:39-08:00"
spec: 2026-12-06-one-state-passing-rule/spec.md
implemented: true
description: "A **fix** review of `2026-12-06-one-state-passing-rule/spec.md`"
fix: 2026-12-06-one-state-passing-rule/review-3.md
previous: 2026-12-06-one-state-passing-rule/review-2.md
next: 2026-12-06-one-state-passing-rule/review-4.md
implemented-by: claude/opus
repaired-on: "2026-12-09T05:28:48-08:00"
---

# Review 3: One state passing rule

The fix is **not production ready**. All three findings from review 2 are verified fixed, including its carried invocation-setter finding. One new finding covers a sibling route the earlier sweeps missed: nested container `proxy` reconstructs its sender from task metadata instead of using the container's captured sender. This selects the wrong file, demotes an authored value to fallback priority, and anchors some explicit inputs at the target. The repair fits the specification and requires no author ruling.

## Previous Finding Verification

Read both earlier reviews and their repair ledgers. Neither contains human rulings or a blocked finding. Review 2 had already verified R1-F1, R1-F2, R1-F3, R1-F5, and R1-F6 fixed; those original instances remain covered by the regression suites. The new proxy instances below are distinguished from the repaired prep instances rather than reopening their accepted behavior or inventing a stronger requirement.

The required inventory is review 2's 62 ledger rows, including the three parent rows. The ranges below include every child row; `clean` claims were checked through their assertions or stated code invariants, not accepted from the ledger alone.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F4 — Null invocation setters disappear at child calls | R1-F4.27.1–.16; R1-F4.16, .26, .28; retained controls R1-F4.1–.15 and .17–.25 | **verified fixed** | All `container_prep_state::setters` events and gates pass, including null and typed setters and failure events. `scope_sender` installs the declaring scope's invocation on groups; `own_sender` installs the nested sequence's on event, gate, and child stacks. The null-setter regressions cover document-loop, blocked, and recovery calls. The task-side-effect probe refuses prep before launch. Read the shared event constructors, group-member stack inheritance, and recovery-before-first-read branch: that branch preserves `InvocationInputLayers::from_layers` and has no prepared values to lose. | None of the required instances. R3-F1's proxy inputs retain invocation setters in the additional controls. |
| R2-F1 — Lifecycle prep snapshots lose supplier, fallback, and isolation metadata | R2-F1.1–.33 | **verified fixed** | The loop pass publishes its prepared `CallSender`; the gate uses `output.sender`. `CallSender::holding` is gone. All scalar, child-null, first-hop explicit-input, mixed-mapping, fallback-file, fallback-chain, returning-prep, and sequence-target gate cases pass. The nested sequence/group event, gate, isolation, fallback-chain, and failure controls pass in `container_prep_state`. Ordinary sequence supplier tests and lifecycle handoff tests pass. Read the root sender delegation, unchanged prep dispatch, nested child/group constructors, and sender-less contexts' no-call invariant. | None of its required prep instances. R3-F1 is a newly found sibling in the separate container proxy constructor. |
| R2-F2 — Fallback error documentation promises a uniform error code | R2-F2.1–.7 | **verified fixed** | Inspected the frontmatter reference, caller skill source, sequence guide, repo skill, CLI remedy table, and flow-control reference. They distinguish the declaration validator from schema-first `parameters/invalid-type` with `type_mismatch`; null still reaches `sequence/invalid-type`. The installed `/home/build/.claude/skills/use-claudine/composition.md` includes the corrected passage. Public declaration-shape and CLI wiring tests assert the actual codes and locations. | None. No error code was renamed or standardized. |

## Unblocked Findings

### R3-F1 — Container proxies construct child inputs using the wrong document scope

**Authority: spec, “Where inherited file values resolve,” “Fallbacks and provider selection,” and acceptance criteria 4, 5, 7, 8, and 11.** An inherited value keeps its original supplier; an authored value retains live-state priority; an explicit relative path in `with:` resolves beside the file holding the call. The defect class is **constructing child layers with the reference identity and authored metadata of a different document from the sender**.

In the Claudine library, [run_container_proxy](claudine/lib/src/composition/sequence/task/sequence.rs:679) clones the task that entered the container. It updates `caller_owner`, but leaves `sender_authored` describing the outer document. [with_scope_sender](claudine/lib/src/composition/sequence/task/mod.rs:1623) then treats the nested container's live values according to that outer authored map. A root-authored inherited file is mistakenly assigned to the child; a child-authored value competing with a received fallback is mistakenly classified as a fallback. The event's newly supplied `CallSender` is bypassed on this route.

There is a second manifestation at the same constructor. When the target is an approved sequence, `task.origin_path` is changed to the target before `run_sequence_with` builds its call layers. `with_scope_sender` uses that path as the explicit call's origin. Both a nested sequence and a group therefore resolve `with: {brief: ./spec.md}` beside the target rather than beside the lifecycle declaration. Prompt targets keep the call's origin and pass that control.

The inherited-file failure also reaches groups loaded from a standalone group file or a group catalog, and inline sequence/group containers declared in a referenced task file. These containers own no document state: their declaring sequence remains the supplier. Replacing `caller_owner` with the declaration file nevertheless makes a root-authored value appear to belong to that file. Moving a group or inline container into its own file therefore changes which file its proxy target reads.

The failures are observable through the worktree's shipped debug CLI with a recording provider; they are not inferred from disagreements between two implementations. All successful probe commands exited zero, so exit-status assertions alone would miss them.

Save these files, with different contents in `spec.md` and `sub/spec.md`:

```yaml
# root.yaml
kind: sequence
brief: ./spec.md
sequence:
  - {name: nested, sequence: ./sub/child.yaml}
```

```yaml
# sub/child.yaml
kind: sequence
initialize: [{proxy: ./leaf.md}]
sequence:
  - {name: approved, when: 'false', compose: ./leaf.md}
```

```markdown
---
$schema: {brief: file}
---
::file {{ brief }}
```

Save the Markdown as `sub/leaf.md`. With `ROOT-SPEC` in the root's `spec.md` and `CHILD-SPEC` in `sub/spec.md`, `claudine sequence --claude --yolo root.yaml` launches **`CHILD-SPEC`**. It must launch **`ROOT-SPEC`**. The false row makes the target known to sequence preflight without executing it as ordinary work.

For the explicit-input failure, change the child to:

```yaml
kind: sequence
initialize:
  - proxy:
      target: ./deep/target.yaml
      with: {brief: ./spec.md}
sequence:
  - {name: approved, when: 'false', sequence: ./deep/target.yaml}
```

Have `sub/deep/target.yaml` declare `kind: sequence` and `sequence: [{name: leaf, compose: ../leaf.md}]`. Put `TARGET-SPEC` in `sub/deep/spec.md`. The launched leaf reads **`TARGET-SPEC`**, but must read **`CHILD-SPEC`**. Putting this lifecycle and approval row on a group in `sub/child.yaml` gives the same wrong result.

For the priority failure, replace the root's `brief` with `default-values: {topic: parent-default}`, and have the child author `topic: child-authored`. Proxy to `sub/middle.md`, which declares `default-values: {topic: middle-default}` and initializes with `prep: ./reads.md`. Let `reads.md` print `TOPIC=[{{ topic }}]`. It prints **`middle-default`**, but must print **`child-authored`**. The same failure occurs when the child's authored value equals `parent-default`; this is not just an equal-value edge case.

#### Required instances and clean controls

The sweep covers the two callers of `run_container_proxy` (nested sequence and group), including external group/catalog and task-file declarations, its prompt and approved-sequence target branches, and the shared call-layer and snapshot consumers. The same colliding-file and fallback fixtures were used throughout. Initialization, start, and success reach the same nested proxy constructor and reproduce the supplier failure. Loop gates refuse proxy recovery before this constructor; no additional gate input builder exists to repair. Root and prompt-document handoffs use the separate captured-request route.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Nested sequence proxy → prompt, including initialize/start/success | Root supplies `brief: ./spec.md`; child leaves it unset | `CHILD-SPEC` | `ROOT-SPEC` |
| R3-F1.2 | Nested sequence proxy → approved sequence → prompt | Same inherited scalar | `CHILD-SPEC` | `ROOT-SPEC` |
| R3-F1.3 | Nested sequence proxy → prompt, leaf file projection | Root supplies `inputs.spec`; child authors `inputs.notes` | `CHILD-SPEC` and `CHILD-NOTES` | `ROOT-SPEC` and `CHILD-NOTES` |
| R3-F1.4 | Nested sequence proxy → middle prep → leaf, fallback classification | Root declares a fallback; child authors an equal or different topic | `middle-default` in both cases | Child's authored topic in both cases |
| R3-F1.5 | Nested sequence proxy → approved sequence, explicit call origin | Call writes `with.brief: ./spec.md` | `TARGET-SPEC` | `CHILD-SPEC` |
| R3-F1.6 | Group proxy → approved sequence, explicit call origin | Same explicit input | `TARGET-SPEC` | `CHILD-SPEC` |
| R3-F1.7 | Nested sequence proxy → prompt | Explicit `with.brief: ./spec.md` or `../spec.md` | Clean: `CHILD-SPEC` or `ROOT-SPEC`, respectively | Same |
| R3-F1.8 | Group proxy → prompt | Inherited root scalar | Clean: `ROOT-SPEC` | Same |
| R3-F1.9 | Group proxy → approved sequence → prompt | Inherited root scalar | Clean: `ROOT-SPEC` | Same |
| R3-F1.10 | Group proxy → prompt | Explicit `with.brief: ./spec.md` | Clean: `CHILD-SPEC` | Same |
| R3-F1.11 | Root sequence captured proxy → prompt | Root scalar, with omitted or explicit input | Clean: `ROOT-SPEC` | Same |
| R3-F1.12 | Nested sequence proxy → prompt | Child authors the same file string as root, or authors it alone | Clean: `CHILD-SPEC` | Same |
| R3-F1.13 | Nested sequence proxy → prompt | Child's preceding runtime `set` writes the inherited file string again | Clean: `CHILD-SPEC` | Same |
| R3-F1.14 | Nested sequence proxy → middle prep → leaf | Parent only took a fallback; child authors no topic | Clean: `middle-default` | Same |
| R3-F1.15 | Group proxy → middle prep → leaf | Declaring child authors a topic equal to the received fallback | Clean: `parent-default` survives as live state | Same |
| R3-F1.16 | Nested sequence proxy → prompt, isolation decision | Child isolates its authored topic; target has fallback | Clean: target reads `fallback` | Same |
| R3-F1.17 | Nested sequence proxy → prompt, invocation priority | `topic=null` or `topic=typed` against target's authored topic | Clean: `fallback` or `typed` | Same |
| R3-F1.18 | Group proxy → approved sequence → prompt, invocation priority | `topic=null` against leaf's authored topic and fallback | Clean: `fallback` | Same |
| R3-F1.19 | Nested sequence proxy → sequence → leaf, immediate-input scope | Null `with.topic` on the sequence; leaf authors `topic: child` | Clean: `child`; the immediate clear is not an invocation setter on the next call | Same |
| R3-F1.20 | Ordinary document proxy/prep, sequence/group prep, loop-gate prep | Permanent colliding-file, mixed-leaf, fallback-chain, and setter fixtures | Clean in the 136-test slice | Preserve their repaired sender metadata |
| R3-F1.21 | Referenced standalone group or selected catalog group proxy → prompt or approved sequence | Root authors `brief`; group declaration is under `sub/` | All four read `CHILD-SPEC` | All four read `ROOT-SPEC` |
| R3-F1.22 | Referenced standalone group or selected catalog group proxy → approved sequence | Group writes `with.brief: ./spec.md` | Both read `TARGET-SPEC` | Both read `CHILD-SPEC` |
| R3-F1.23 | Inline sequence or group in a referenced `kind: task` file, proxy → prompt or approved sequence | Root authors `brief`; task declaration is under `sub/` | All four read `CHILD-SPEC` | All four read `ROOT-SPEC` |
| R3-F1.24 | Inline sequence or group in a referenced task file, proxy → approved sequence | Task's container writes `with.brief: ./spec.md` | Both read `TARGET-SPEC` | Both read `CHILD-SPEC` |
| R3-F1.25 | Prep controls for standalone/catalog groups and task-file sequence/group containers | Same inherited scalar and explicit `with.brief` to a sequence target | Clean in all eight probes: `ROOT-SPEC` for inherited input, `CHILD-SPEC` for the explicit input | Same |
| R3-F1.26 | Prompt-target proxy controls for standalone/catalog groups and task-file sequence/group containers | Explicit `with.brief: ./spec.md` written under `sub/` | Clean in all four probes: `CHILD-SPEC` | Same |

The file cases follow the constructed source into the receiving schema's file projection and the actual transcluded prompt. The topic cases follow its classification through the receiving defaults and another prep, where the incorrect fallback priority changes the result. Invocation and isolation controls check the other decisions carried by the same sender.

Recommended repair: construct the container proxy's inputs from its owning event sender and current writes, using the shared capture/builder, and carry those complete layers through target dispatch. Keep the call's authoring context separate from the target's identity. An equivalent repair may correct the metadata before construction, but must preserve the child's own authored map, received layers, invocation, isolation, and per-leaf suppliers. Add focused public-result regressions and representative CLI cases for both target branches and both container callers. No new path syntax, format, provider-specific branch, or defensive escaping layer is needed.

## Blocked Findings

None. R3-F1 is entirely within the existing scope and decisions. No item warrants a pipeline stop or post-cycle human review.

## Recurrence

R3-F1 repeats the metadata-reconstruction class of **review-1.md, R1-F2** and **review-2.md, R2-F1**, at a **sibling route the earlier sweeps missed**. It includes repair-induced scalar supplier regressions: source comparison with the committed pre-repair implementation shows that `of_state` previously retained an equal inherited scalar's source. The first repair correctly replaced equality inference with authored metadata, but the proxy's cloned task still describes the outer document, so those scalar cases now acquire the wrong supplier. The explicit-input-origin instances were already present in that committed constructor. This is not a regression of the repaired prep routes.

The second repair supplied real senders to prep events and document-loop gates. Neither repair followed the separate `ContainerEventDecision::Proxy` dispatch into its cloned task, its retained outer `sender_authored`, and its changed target `origin_path`. The original fixed cases remain fixed; these proxy instances and consumers were missing from the earlier inventories.

The missing sweep was nested sequence/group proxy → prompt/sequence target → file projection and fallback classification, including declarations extracted into group/catalog and task files. R3-F1.1–.26 enumerate those sites and their controls now. The requirement remains bounded: pass the already represented sender facts through this remaining constructor. This does not require new machinery to protect synthetic inputs.

## Input robustness matrix

The repair under review changes sender transport, not file loaders. The earlier shared `default-values` declaration validator remains relevant: malformed whole declarations and reserved keys produce located typed errors before that document launches. Exceptions are omission and `{}` (no fallback), null entries inside an admitted mapping (no fallback for that key), and ordinary mapping values (data judged by the receiving schema).

The public declaration tests cover omission, whole null, wrong whole types, empty mapping, valid/null entries, and reserved names. Shared receiver-schema tests cover invalid collection members and empty-list controls. CLI wiring checks direct composition and called documents, including schema-first error codes and locations. These tests are declared in the L1 targets and enabled by the canonical recipe. The source audit checked `Option`, serde defaults, null filtering, `as_object`, `unwrap_or_default`, and fallible-read suppression around the changed declarations and snapshot readers. No additional permissive parser defect was established. R3-F1 operates on admitted values and loses their metadata; it is not a new loader or shape-validation problem.

## Verification and acceptance coverage

Reviewed the spec and plan, both previous reviews and ledgers, current source and repair diff, implementation log, affected docs and caller/repo skills, and test registration. The spec was left untouched. Review 2's `next` was set without changing its `implemented` or `implemented-by` claims.

Executed on Linux:

| Check | Result |
| --- | --- |
| `just test-slice 'test(/^container_prep_state::/) \| test(/^null_invocation_setter::/) \| test(/^sequence_supplier_origin::/) \| test(/^lifecycle_handoff_state::/)'` in `claudine/` | 136 passed; none reached five seconds |
| `just test --no-fail-fast` in `claudine/` | 17,563 passed, 16 skipped; none reached five seconds; 11 min 3 s including build |
| `just test-slice 'test(/^inherited_frontmatter::/)'` in `darkmatter/` | 14 passed; none reached five seconds |
| Direct debug-CLI probes using isolated fixture homes, launch directories, minimal PATH, no audio, unreachable daemon endpoint, and a recording Claude stub | Reproduced every failing row and additional clean controls above; each admitted probe completed below two seconds |
| `just check-tier-coverage claudine` and `darkmatter` | Both passed; zero stranded tests |
| `git diff --check` | Passed |

The CLI probes used a bounded subprocess timeout and temporary files, with no external provider or terminal window. The malformed Markdown-row experiments, root-to-YAML admission refusals, root-reference cases that dispatched no lifecycle, and forbidden loop-gate proxy were excluded as evidence of a state-passing failure. The admitted positive controls establish which fixtures actually reached the reviewed constructor. No production or test source was changed by this review.

| Spec requirement | Appropriate verification level and evidence | Assessment |
| --- | --- | --- |
| 1: router inheritance, dispatch paths, returning prep | L1 public inputs and recording-provider prompts | Previous prep failures fixed; container proxy supplier failure remains |
| 2: child precedence, null, mappings/lists, invocation and explicit inputs | L1 public preparation and CLI regressions | Merge and null controls pass; proxy input origin needs R3-F1 |
| 3: sender isolation and lexical bindings | L1 schema/input tests and CLI controls | Repaired prep isolation and proxy isolation control pass |
| 4–5: chains, runtime state, file suppliers, literal data | L1 colliding-file and recorded-prompt fixtures | Nested proxy file supplier and mapping leaves fail under R3-F1 |
| 6: rereads, retry/resume/loop retention, unchanged file bytes | L1 lifecycle/harness and filesystem assertions | Existing regressions cover these paths; repaired gate transport retains the prepared sender |
| 7: fallback rank and provider/model at launch and preview | L1 public predictions, launch arguments, and chained prompts | Existing selection fixes pass; nested proxy demotes authored topic to fallback |
| 8: inline/extracted state and explicit row paths | L1 paired reference and supplier-origin tests | Ordinary calls pass; extracted nested proxy must preserve supplier and call context |
| 9: preflight/preview/execution agreement; passive no-dispatch | L1 public reports and hermetic launches | Existing agreement tests remain; passive checks intentionally cannot prove runtime proxy capture |
| 10: suites, docs/prompts, terminal stream ownership | L1 state tests; existing L2 real-terminal stream capture | Prior record contains the full Darkmatter runs and focus-safe terminal evidence. This review adds no terminal rendering/input changes |
| 11: one builder and Darkmatter merge | Source audit and L1 boundary tests | Builder is shared; container proxy supplies wrong facts to it |

No spec requirement here requires keyboard encoding or mouse behavior at Level 3. Existing L2 stream-ownership evidence remains applicable; it was not rerun for a metadata-only repair. Cross-OS proof is left to CI and does not affect readiness. The relevant repair's passing lint is recorded in review 2; the review edits only records.

### Reported slow tests

No review-run test reached five seconds on Linux, including the full Claudine suite. Prior Windows/WSL2 observations are carried below as reported; incomplete historical timing records are not new findings.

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

Corrected `implementation-log.md` in place. Its current Phase 3 text still described review 2's prep/gate failures as present, and its container-handoff bullet incorrectly said `run_container_proxy` adopts captured inputs. A dated review 3 note records the passing 136-test slice and the direct proxy file/fallback reproductions. The prior dated observation remains historical. These record corrections are separate from R3-F1 and create no human-review item.

## Repair

> **started at:** 2026-12-09T05:28:48-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Container proxies construct child inputs using the wrong document scope. Class: a child call's layers are built from a reconstructed sender (a cloned task's authored map, owner, or origin) describing a different document than the scope that sends the call, or its explicit `with:` is anchored at the target instead of the file holding the call | fixed | Sweep: `rg` over `sequence/` for task clones, `caller_owner`, `sender_authored`, `origin_path` rewrites, and every caller of `with_scope_sender`/`call_layers*`/`scope_sender`/`own_sender`/`Sender {`/`build_child_inputs`: one defective constructor (`run_container_proxy`, two branches, two callers); no sibling constructor. Repair: both proxy arms now build the layers once at the firing event with `CallCapture::child_inputs("proxy", …)` from the container's own captured sender (nested sequence: `own_sender` on the event stack; group: `scope_sender`), plus writes since, with `with:` anchored at the file holding the `proxy`; `run_container_proxy` takes those layers and hands them unchanged to `run_sequence_with(…, Some(layers))` or `prompt_request_from(…, layers)`. Removed the `caller_owner` rewrite, `TaskExecution::handoff`, and `Sender::handoff`. Every child row below is fixed or clean |
| R3-F1.1 | Nested sequence proxy → prompt (initialize/start/success), inherited root `brief` → `ROOT-SPEC` | fixed | `container_proxy_state::suppliers::nested_prompt_{initialize,start,success}` → `ROOT-SPEC` |
| R3-F1.2 | Nested sequence proxy → approved sequence → prompt, inherited root `brief` → `ROOT-SPEC` | fixed | `container_proxy_state::suppliers::nested_sequence` → `ROOT-SPEC` |
| R3-F1.3 | Nested sequence proxy → prompt, mapping projection: root `inputs.spec`, child `inputs.notes` → `ROOT-SPEC` and `CHILD-NOTES` | fixed | `container_proxy_state::suppliers::nested_prompt_mapping` → `ROOT-SPEC` and `CHILD-NOTES` |
| R3-F1.4 | Nested sequence proxy → middle prep → leaf: child-authored topic (equal or different from parent fallback) → child's topic | fixed | `container_proxy_state::fallbacks::nested_authored_differs` → `child-authored` (was `middle-default`, reproduced failing before the repair); `fallbacks::nested_authored_equals` → child's authored `parent-default` |
| R3-F1.5 | Nested sequence proxy → approved sequence, explicit `with.brief: ./spec.md` → `CHILD-SPEC` | fixed | `container_proxy_state::explicit_inputs::nested_sequence` → `CHILD-SPEC` (was `TARGET-SPEC` before the repair) |
| R3-F1.6 | Group proxy → approved sequence, explicit `with.brief: ./spec.md` → `CHILD-SPEC` | fixed | `container_proxy_state::explicit_inputs::inline_group_sequence` → `CHILD-SPEC` (was `TARGET-SPEC`) |
| R3-F1.7 | Control: nested sequence proxy → prompt, explicit `./spec.md` / `../spec.md` → `CHILD-SPEC` / `ROOT-SPEC` | clean | `container_proxy_state::explicit_inputs::nested_prompt_beside` → `CHILD-SPEC`; `nested_prompt_parent` → `ROOT-SPEC` |
| R3-F1.8 | Control: group proxy → prompt, inherited root scalar → `ROOT-SPEC` | clean | `container_proxy_state::suppliers::inline_group_prompt` → `ROOT-SPEC` |
| R3-F1.9 | Control: group proxy → approved sequence → prompt, inherited root scalar → `ROOT-SPEC` | clean | `container_proxy_state::suppliers::inline_group_sequence` → `ROOT-SPEC` |
| R3-F1.10 | Control: group proxy → prompt, explicit `./spec.md` → `CHILD-SPEC` | clean | `container_proxy_state::explicit_inputs::inline_group_prompt` → `CHILD-SPEC` |
| R3-F1.11 | Control: root sequence captured proxy → prompt, omitted or explicit input → `ROOT-SPEC` | clean | `container_proxy_state::suppliers::root_prompt_omitted` and `root_prompt_explicit` → `ROOT-SPEC` |
| R3-F1.12 | Control: nested sequence proxy → prompt, child authors same string as root or alone → `CHILD-SPEC` | clean | `container_proxy_state::suppliers::nested_child_authors_same_string` and `nested_child_authors_alone` → `CHILD-SPEC` |
| R3-F1.13 | Control: nested sequence proxy → prompt, child's runtime `set` rewrites the string → `CHILD-SPEC` | clean | `container_proxy_state::suppliers::nested_child_runtime_write` (`start: [set brief, proxy]`) → `CHILD-SPEC`; the capture adds writes made after the event sender was built |
| R3-F1.14 | Control: nested sequence proxy → middle prep → leaf, parent only took fallback, child authors none → `middle-default` | clean | `container_proxy_state::fallbacks::nested_fallback_only` → `middle-default` |
| R3-F1.15 | Control: group proxy → middle prep → leaf, declaring child authors topic equal to received fallback → `parent-default` as live state | clean | `container_proxy_state::fallbacks::inline_group_declaring_child_authors` → `parent-default` as live state |
| R3-F1.16 | Control: nested sequence proxy → prompt, child isolates its authored topic → target reads its `fallback` | clean | `container_proxy_state::fallbacks::nested_isolated` → `fallback` |
| R3-F1.17 | Control: nested sequence proxy → prompt, invocation `topic=null` / `topic=typed` → `fallback` / `typed` | clean | `container_proxy_state::invocation::nested_prompt_null_setter` → `fallback`; `nested_prompt_typed_setter` → `typed` |
| R3-F1.18 | Control: group proxy → approved sequence → prompt, invocation `topic=null` → `fallback` | clean | `container_proxy_state::invocation::inline_group_sequence_null_setter` → `fallback` |
| R3-F1.19 | Control: nested sequence proxy → sequence → leaf, null `with.topic` → leaf's `child` | clean | `container_proxy_state::invocation::nested_sequence_null_with` → `child` |
| R3-F1.20 | Control: ordinary document proxy/prep, sequence/group prep, loop-gate prep keep repaired sender metadata (136-test slice) | clean | Regression slice `container_prep_state`, `null_invocation_setter`, `sequence_supplier_origin`, `lifecycle_handoff_state`: 136 passed after the repair; full suite passed |
| R3-F1.21 | Standalone group file / catalog group proxy → prompt or approved sequence, root-authored `brief` → `ROOT-SPEC` (four cases) | fixed | `container_proxy_state::suppliers::{group_file,catalog_group}_{prompt,sequence}` → `ROOT-SPEC` (4 tests) |
| R3-F1.22 | Standalone / catalog group proxy → approved sequence, explicit `with.brief: ./spec.md` → `CHILD-SPEC` | fixed | `container_proxy_state::explicit_inputs::{group_file,catalog_group}_sequence` → `CHILD-SPEC` (both `TARGET-SPEC` before the repair) |
| R3-F1.23 | Inline sequence or group in a `kind: task` file, proxy → prompt or approved sequence, root-authored `brief` → `ROOT-SPEC` (four cases) | fixed | `container_proxy_state::suppliers::task_{sequence,group}_{prompt,sequence}` → `ROOT-SPEC` (4 tests) |
| R3-F1.24 | Inline sequence or group in a task file, proxy → approved sequence, explicit `with.brief: ./spec.md` → `CHILD-SPEC` | fixed | `container_proxy_state::explicit_inputs::task_{sequence,group}_sequence` → `CHILD-SPEC` (both `TARGET-SPEC` before the repair) |
| R3-F1.25 | Control: prep from standalone/catalog groups and task-file containers → `ROOT-SPEC` inherited, `CHILD-SPEC` explicit | clean | `container_proxy_state::prep_controls::*` (8 tests): inherited → `ROOT-SPEC`, explicit → `CHILD-SPEC` |
| R3-F1.26 | Control: prompt-target proxy from standalone/catalog groups and task-file containers, explicit `./spec.md` → `CHILD-SPEC` | clean | `container_proxy_state::explicit_inputs::{group_file,catalog_group,task_sequence,task_group}_prompt` → `CHILD-SPEC` |
| R3-F1.27 | Sweep: nested sequence `body_task` clone (`task/sequence.rs` step with no task) keeps the outer owner and authored map | clean | Invariant: the body request built from the `body_task` clone overwrites every sender-derived field (`sequence_caller_inputs`, `data_defaults`, `inherited`, `value_tiers`, `set_overrides`) from `own_inputs(…)` plus the container's runtime writes, and the clone's `with` is cleared, so nothing from the outer owner reaches the request. Existing sequence body-mode suites pass |
| R3-F1.28 | Sweep: approved-sequence proxy target's reread (`prepare_nested_sequence`) consumes the handoff layers built at the proxy, not a second reconstruction | fixed | Handed layers become `called`; `OwnDocument.handed` makes the `start` reread skip the `refreshed_inputs` rebuild, so the target is prepared from the proxy's layers. Covered by every approved-sequence case above (.2, .5, .9, .18, .19, .21–.24) |
| R3-F1.29 | Found late: the removed `handoff: true` flag spread through `..*self` to the tasks of a sequence reached by proxy, building their own calls as lifecycle `proxy` calls that dropped each task's `default-values`; expected: an ordinary task call whose own fallback is nearest | fixed | Flag removed; `container_proxy_state::fallbacks::nested_sequence_task_defaults` (root declares `parent-default`, the proxied sequence's row declares `row-default`) → `row-default` |

> **inventory complete:** 29 rows


### Outcome

**Complete**, in about 28 min (05:28–05:57 PT). Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Child rows: 12 fixed (including one `Found late:` row) and 17 clean. No finding or child row remains open.

Cross-OS check: not run. None of the criteria applied. The repair chooses which existing sender and authoring context feed the shared builder; it adds no path manipulation, file-system, process, or terminal code and no `#[cfg]`. Only `claudine` and `claudine-cli` changed. The new suite, like its sibling recorder suites, is `#[cfg(unix)]`.

| Check (Linux) | Result |
| --- | --- |
| `just test --no-fail-fast` in `claudine/` | 17,613 passed, 16 skipped; none at or above 5 s (run before the R3-F1.29 test was added) |
| `just test-slice 'test(/^container_proxy_state::/)'` | 51 passed, including R3-F1.29; slowest under 2 s |
| `just test-slice` over `container_prep_state`, `null_invocation_setter`, `sequence_supplier_origin`, `lifecycle_handoff_state` | 136 passed |
| `just lint` in `claudine/` | Passed |
| `just check-tier-coverage claudine` | Passed; 0 stranded |
| `git diff --check` | Passed |
