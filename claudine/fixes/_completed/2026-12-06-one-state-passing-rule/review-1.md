---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Root reference execution promotes parent runtime writes above child values
      result: fixed
    - id: R1-F2
      priority: high
      description: Sequence snapshots reconstruct file origins incorrectly from equal values
      result: fixed
    - id: R1-F3
      priority: high
      description: Provider selection revives cleared or isolated state through root references
      result: fixed
    - id: R1-F4
      priority: high
      description: Null invocation setters disappear at child calls
      result: fixed
    - id: R1-F5
      priority: medium
      description: Empty child models use a displaced inherited model at launch
      result: fixed
    - id: R1-F6
      priority: medium
      description: Prompt fallback declarations bypass the shared shape contract
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-08T23:13:26-08:00"
spec: 2026-12-06-one-state-passing-rule/spec.md
implemented: true
description: "A **fix** review of `2026-12-06-one-state-passing-rule/spec.md`"
fix: 2026-12-06-one-state-passing-rule/review-1.md
next: 2026-12-06-one-state-passing-rule/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-08T23:30:13-08:00"
---

# Review 1: One state passing rule

The fix is **not production ready**. Six findings remain. Each can be repaired within the existing specification and author decisions; none needs a human ruling. This is the first review, so there are no previous findings to close or carry forward.

The shared builder and Darkmatter's child-first merge provide the intended foundation. The remaining failures occur where callers reconstruct information or selection code consults values outside those layers. Passing tests also deliberately preserve several departures from the specification.

## Findings

### R1-F1 — Root reference execution promotes parent runtime writes above child values

**Authority: spec, acceptance criteria 2, 8, 9, and 11.** The child keeps its authored value; a parent's runtime write is inherited state. Root references must use the common input construction, and preflight and execution must agree on known inputs. The defect class is **retaining the parent's above-document layers when entering a child**.

In Claudine, [judge_referenced_root_document](claudine/cli/src/commands/wrap/sequence/iterate.rs:668) builds the correct call, but copies only its inherited values and defaults into the parent's previous layers. The parent's runtime overrides survive above the receiving document. [root_step_guard](claudine/cli/src/commands/wrap/sequence/task_run.rs:265), which decides whether a row runs, also receives those overrides before this preparation.

Reproduction, using the existing `sequence_referenced_state` fixture pattern:

```yaml
# root.yaml
kind: sequence
rank: 9
initialize: [{ set: { rank: 8 } }]
sequence: ./sub/child.yaml
```

```yaml
# sub/child.yaml
kind: sequence
rank: 1
sequence:
    - { name: observe, shell: "echo RANK={{ rank }}" }
```

`claudine sequence root.yaml --yolo` approves `echo RANK=1`, then refuses execution because the command has become `echo RANK=8`. With a fixed command and `when: "rank == 1"`, the row is incorrectly skipped. These are ordinary scalar inputs, not an escaping edge case.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Root whole-document reference, row composition and command admission | Root initializes `rank: 8`; child authors `rank: 1` | Approval for 1; execution reads 8 and fails | Child reads 1; approved command runs |
| R1-F1.2 | Root whole-document reference, row guard | Same documents; `when: rank == 1`, fixed command | Row skipped | Row runs |
| R1-F1.3 | Nested whole-document sequence call | Same write and child, reached by a nested task | Clean: prints `RANK=1` | Child reads 1 |
| R1-F1.4 | Static root reference without the initialization write | Existing `a_root_reference_rows_read_their_documents_values_not_the_roots` fixture | Clean by its declared inputs and assertions: child reads 1 | Child reads 1 |
| R1-F1.5 | Empty referenced-document schema admission | Existing authored-value/invalid-root-write regression | Clean: authored child value is accepted | Authored child value wins |
| R1-F1.6 | Lifecycle `proxy`/`prep` | Existing three-document and target-authored-value tests, rerun | Clean: target value wins over sender writes | Target value wins |

Use the complete layers returned by the builder at the root reference boundary, and evaluate row guards against the same prepared child view. Preserve writes made subsequently by the child itself. Remove the corresponding exception from `claudine/docs/topics/flow-control/sequences.md`; it records the defect rather than a spec-authorized exception. Add regressions for both the command and guard decisions.

### R1-F2 — Sequence snapshots reconstruct file origins incorrectly from equal values

**Authority: spec, acceptance criteria 4 and 5, and “Where inherited file values resolve.”** Origins must survive each hop and remain distinct for inherited and child-authored leaves in one mapping. The defect class is **inferring who supplied a value from equality instead of carrying its recorded source**.

Claudine's [DocumentInputSnapshot::of_state](claudine/lib/src/composition/child_inputs.rs:171), used by [Sender::snapshot](claudine/lib/src/composition/sequence/caller_values.rs:59), compares complete top-level values. If a child adds one mapping leaf, the resulting map no longer equals the received map, so the inherited leaves lose their origins. Conversely, an equal child-authored scalar is classified as still inherited. The task runner then uses these reconstructed sources when preparing the next prompt.

Reproduction: `root.yaml` supplies `inputs: {spec: ./spec.md}` and calls `sub/child.yaml`. That child authors `inputs: {notes: ./notes.md}` and calls `sub/leaf.md`. The leaf declares both properties as `file`. Create both root `spec.md` and `sub/spec.md`, with different contents. The leaf receives **`sub/spec.md`**, although the root supplied that leaf; `sub/notes.md` is correct. A second reproduction has both sequence documents author `source-file: ./spec.md`. When the leaf first types that scalar as a file, it incorrectly receives the root's file instead of the child's.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Root reference → prompt preparation | Mixed-origin mapping | Both file leaves anchored in `sub/` | Spec beside root; notes beside child |
| R1-F2.2 | Nested reference → prompt preparation | Same mapping | Both anchored in `sub/` | Separate supplier directories |
| R1-F2.3 | Group leg → referenced sequence → prompt | Same mapping | Both anchored in `sub/` | Separate supplier directories |
| R1-F2.4 | Root reference → prompt preparation | Child authors same scalar text as parent | Root file selected | Child file selected |
| R1-F2.5 | Nested reference → prompt preparation | Same equal scalar | Root file selected | Child file selected |
| R1-F2.6 | Two lifecycle proxies → prompt preparation | Same mixed-origin mapping | Clean: root spec and child notes | Separate supplier directories |
| R1-F2.7 | Two returning prep calls → prompt preparation | Same mixed-origin mapping | Clean: root spec and child notes | Separate supplier directories |
| R1-F2.8 | Nested sequence runtime write → prompt preparation | Child writes the same scalar it inherited | Clean: child file selected | Runtime writer becomes supplier |
| R1-F2.9 | Shared builder with a prepared sender | Existing mixed-mapping and two-hop public preparation tests, rerun | Clean: leaf origins retained | Original supplier per winning leaf |
| R1-F2.10 | Darkmatter local inclusion and file projection | Existing mixed-mapping, equal-value, and call-then-include public tests, rerun | Clean: supplier-specific file paths | Original supplier per winning leaf |

Carry preparation winners through sequence scopes, including authored overrides and per-leaf sources, instead of rebuilding them by comparison. Reuse Darkmatter's existing source representation. Extend the sequence regressions through public prompt preparation, reference checks, and passive checking so a wrong supplier cannot silently select a different existing file.

### R1-F3 — Provider selection revives cleared or isolated state through root references

**Authority: spec, acceptance criteria 2, 3, 7, 9, and 11.** An explicit null must mask the parent's defined value, isolation must withhold it, and provider selection must read the same winning inputs as other consumers. The defect class is **a selection fallback bypassing the admitted input layers**.

Claudine's [enclosing_target](claudine/cli/src/commands/wrap/sequence/providers.rs:747), which selects a provider when a task has none, reads enclosing documents' raw hints. [collect_sites](claudine/cli/src/commands/wrap/sequence/providers.rs:223) enables this route when the root references another whole sequence document. This can restore an agent the builder correctly cleared or isolated, then attach the raw enclosing model as well.

Reproduction: root `agent: claude`, `sequence: ./sub/rows.yaml`; referenced rows contain `{name: t, prompt: ./target.md, with: {agent: null}}`; target is an ordinary prompt with no agent. Configure no agent default and install recording Claude and Codex stubs. The real command launches Claude, and passive preview reports Claude. It should report the existing missing-provider condition without launching. Replacing the null input with a sender-side `$schema: {agent: 'string(isolated)'}` also leaks Claude.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Referenced root's direct prompt task | Explicit null; no fallback | Claude launches | Missing provider; no launch |
| R1-F3.2 | Nested sequence inside that root reference | Same null | Claude launches | Missing provider |
| R1-F3.3 | Group leg inside that root reference | Same null | Claude launches | Missing provider |
| R1-F3.4 | Root reference with isolated sender agent | Agent isolated at root, no target agent/default | Claude launches | Missing provider |
| R1-F3.5 | Passive provider/model projection | R1-F3.1 with `--dry-run --json` | Success; models report names Claude | Located missing-provider result |
| R1-F3.6 | Direct root task, nested task, and group without root extraction | Same null, no fallback | Clean: all refuse missing provider | Missing provider |
| R1-F3.7 | Lifecycle proxy and prep | Same null, target authors Codex | Clean: authored and inherited agents are masked; missing provider | Missing provider |
| R1-F3.8 | Explicitly declared fallback | Existing `empty_hint_with_null_inherits`, rerun | Clean: `default-values.agent: claude` selects Claude | Declared fallback remains available |
| R1-F3.9 | Raw enclosing model projection at launch | Root authors `model: parent-model`; referenced prompt task clears both agent and model | Claude launches with `--model parent-model` | Both defined hints remain masked; no provider launch without a fallback |

Remove raw enclosing state from provider fallback selection and consume the folded effective hints/defaults instead. Preserve source explanations using the winning input's recorded source. Repair the accompanying `document.model` fallback in the same function, verified by R1-F3.9. Retain the distinction between a declared fallback, which is valid, and an enclosing defined value, which is masked.

### R1-F4 — Null invocation setters disappear at child calls

**Authority: spec, “The rule,” items 1–2, and acceptance criteria 2 and 11.** Invocation setters apply to every document and outrank immediate inputs; the spec does not authorize dropping null setters. The defect class is **discarding an explicitly supplied higher-priority value before layering**.

Claudine's [build_child_inputs](claudine/lib/src/composition/child_inputs.rs:642) skips every null invocation value. This affects ordinary properties as well as selection keys. For a target authoring `topic: child` and `default-values: {topic: fallback}`, call it with `with: {topic: call}` and invoke the command with `topic=null`. Every tested task/handoff receives `call`, not the fallback available after the invocation clears the key. A root whole-document reference with no `with:` reads `child` instead.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Initialize proxy | Invocation null versus call's topic | `TOPIC=[call]` | `TOPIC=[fallback]` |
| R1-F4.2 | Returning prep | Same inputs | `TOPIC=[call]` | `TOPIC=[fallback]` |
| R1-F4.3 | Direct prompt task | Same inputs | `TOPIC=[call]` | `TOPIC=[fallback]` |
| R1-F4.4 | Nested inline sequence task | Same inputs | `TOPIC=[call]` | `TOPIC=[fallback]` |
| R1-F4.5 | Group prompt leg | Same inputs | `TOPIC=[call]` | `TOPIC=[fallback]` |
| R1-F4.6 | Root whole-document reference | Invocation null versus child's own topic/default | `TOPIC=child` | `TOPIC=fallback` |
| R1-F4.7 | Provider prediction and actual selection | Existing null-agent setter tests, rerun | Both deliberately leave the child's agent | Invocation clear must survive both paths |
| R1-F4.8 | Shared builder/preparation control | Non-null invocation value versus `with:` | Clean in rerun public preparation and CLI tests | Invocation value wins |
| R1-F4.9 | Explicit-null call control | No invocation setter; `with.topic: null` | Clean in rerun public preparation and CLI tests | Defined values masked; fallback available |

Carry null setters through the same invocation layer as other setters. Update the tests that currently encode dropping them, plus the contrary statements in the flow-control reference and repo/caller skills. This is a bounded repair using the existing explicit-null mechanism; no new null syntax or author decision is needed.

### R1-F5 — Empty child models use a displaced inherited model at launch

**Authority: spec, matching-mapping rules and acceptance criteria 2, 7, and 11.** A child's non-null scalar or list replaces the parent's value, and model selection must use that winning value. The defect class is **reopening a lower layer after the merged value has already won**.

Claudine's [apply_model_input](claudine/lib/src/composition/prepare.rs:2218), which prepares provider-selection hints, explicitly retrieves an inherited model when the composed model parses as no hint. [predict_key](claudine/lib/src/composition/sequence/preflight/providers.rs:503) duplicates that exception. With root `model: parent-model` and child `model: ''`, the recorded prompt says `MODEL=[]`, but the provider receives `--model parent-model`. Preview also names `parent-model`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Sequence prompt launch | Child authors empty model string | Parent model passed to provider | Normal environment/configured/provider fallback |
| R1-F5.2 | Proxy target launch | Same field | Parent model passed | Normal fallback |
| R1-F5.3 | Prep target launch | Same field | Parent model passed | Normal fallback |
| R1-F5.4 | Passive sequence model prediction | Same field | Parent model reported | Same fallback selection as launch |
| R1-F5.5 | Both selection readers, empty-list siblings | `[]` or a list containing only empty strings | Code invariant: `parse_model_hint` returns `None`, so the same inherited-model branches apply | Empty authored list replaces parent's list/value |
| R1-F5.6 | Nonempty authored model and explicit null controls | Existing authored-model, cross-provider, null-clear, and invocation-model tests, rerun where selected | Clean: populated model wins; null clears to a fallback | Existing spec behavior |

Remove the inherited-model retry after parsing the winning value, and remove the prediction exception. Keep the existing interpretation that an empty winning hint names no model; let the ordinary environment and configured/provider-default selection handle it. Add a control for an empty model list as well as the empty string.

### R1-F6 — Prompt fallback declarations bypass the shared shape contract

**Authority: implementation design, plan principle 13 (“A null or scalar at the whole-map position remains invalid”), and defect in the public preparation path.** Malformed declarations are accepted as though they were absent, so an author's invalid fallback configuration can silently launch without its intended values. The defect class is **coercing an invalid declaration to no entries through `as_object`**.

Claudine's [canonical_compose_options](claudine/lib/src/composition/prepare.rs:600) reads prompt `default-values` with `and_then(Value::as_object)`, while [validate_default_values](claudine/lib/src/composition/sequence/grammar.rs:547) protects sequence declarations. The public preparation test `preparation_accepts_a_prompts_malformed_default_values` explicitly proves that null, scalar, list, and a reserved key all succeed without supplying a fallback. CLI admission rejects scalar/list prompt declarations, but accepts null and reserved names. Direct compose, proxy targets, prep targets, and prompt tasks were reproduced through the shipped CLI.

Default outcome required by the design: malformed whole declarations fail with an existing located typed error before that document launches. Exceptions are absence, `{}`, and null entries inside a valid mapping; they contribute no fallback. Values inside a valid mapping remain data until the receiver's schema judges them.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F6.1 | Public prompt preparation | Null, scalar, list, reserved `seq` entry | All accepted; no fallback | Typed refusal |
| R1-F6.2 | Direct compose admission | Null / reserved entry | Provider launches | Refusal before launch |
| R1-F6.3 | Proxy target admission | Whole null | Target launches | Refusal before target launch |
| R1-F6.4 | Prep target admission | Whole null | Target launches; caller continues | Refusal before target launch |
| R1-F6.5 | Sequence prompt-task admission | Whole null | Prompt launches | Refusal before prompt launch |
| R1-F6.6 | CLI prompt admission, remaining invalid whole shapes | Scalar and list | Clean: `parameters/invalid-type`, no launch | Located refusal |
| R1-F6.7 | Sequence root, Markdown sequence root, inline container, group leg, task file, called sequence document | Valid map control and whole-null edit, existing public check matrix rerun | Clean: controls accepted; null refused at authored property | Same outcome on all routes |
| R1-F6.8 | Shared sequence declaration validator | Absent, empty map, null entry, scalar, list, reserved entry | Clean: documented exceptions accepted; malformed shapes refused | Same contract |
| R1-F6.9 | Public prompt preparation controls | Valid fallback, `{}`, null entry | Clean: valid value fills; empty/null entries contribute none | Existing fallback semantics |

The field-shape sweep covers absence, explicit null, wrong whole type (scalar/list), and empty mapping. Entry-level wrong types are not invalid declaration shapes: the receiver's schema judges them. The rerun public matrix also checks mixed/all-invalid typed lists and empty valid lists. No file loader was added or changed here; duplicate keys, trailing content, and format-specific document parsing remain owned by the existing loaders.

Use one common declaration validation at public prompt preparation, with existing parameter errors and authored locations, and feed only admitted maps into input construction. Keep the existing sequence validator's reserved-name policy. Replace the test that asserts acceptance of malformed prompt declarations; extend its public-result matrix instead of adding a process spawn per shape. Error-category selection is an ordinary implementation choice within the existing registered taxonomy.

## Verification and acceptance coverage

The review compared the spec, plan, implementation log, relevant source changes from the fix's first implementation commit (`7f7756a2b`) through `cc41d265e`, docs, skills, test registration, and call-site wiring. The two requested parallel readers independently extracted the implementer's decisions before the comparison. There is no separate implementation-record file.

Executed on Linux:

| Verification | Result |
| --- | --- |
| Claudine `just test-slice` over `lifecycle_handoff_state`, `sequence_child_inputs_agreement`, and `sequence_task_providers::empty_hint*` | 76 passed; none at or above 5 seconds |
| Claudine `just test-slice` over `composition::child_inputs::tests` and `composition::sequence::preflight::declaration_shapes_tests` | 60 passed; none at or above 5 seconds |
| Darkmatter `just test-slice 'test(/^inherited_frontmatter::/)'` | 14 passed; none at or above 5 seconds |
| Claudine exact-test slice for static root precedence and the two empty-reference authored-value controls | 3 passed; none at or above 5 seconds |
| Temporary CLI probes using the existing `CliProcessFixture` and recording providers | Reproduced the failures and clean sibling cases in the findings; none at or above 5 seconds |
| `just check-tier-coverage claudine` and `darkmatter` | Both passed with zero stranded tests |

The first slice request selected 225 tests and was refused by the 200-test limit; the narrower runs above executed. The first Claudine tier listing failed because the temporary probe module used a fixture-only helper without a feature guard. The probes were removed, the original test files restored, and the audit passed. Two exploratory probes were excluded from findings: one expected a referenced root's empty list to run a separate lifecycle, and one used an unadmitted schema-slot expression. Neither establishes a contract failure.

All permanent tests inspected have declared targets and live tiers. The new CLI modules are registered in `cli/tests/l1/main.rs`; the public shape matrix is registered in `sequence/preflight/mod.rs`; the terminal capture regression remains in the declared Level-2 binary. No terminal window was opened by this review.

| Acceptance criteria | Appropriate level and evidence | Review outcome |
| --- | --- | --- |
| 1: routers, dispatch paths, loops, returning prep | L1 recording-provider CLI tests | Basic paths pass |
| 2: precedence, merge shapes, explicit null | L1 public composition and CLI | R1-F1, R1-F4, R1-F5 |
| 3: sender isolation and lexical metadata | L1 public schema/input tests and CLI | R1-F3 leaks isolated provider state on root references |
| 4–5: chains, resolved data, file suppliers | L1 public composition and CLI with colliding filenames | Lifecycle controls pass; R1-F2 affects sequence suppliers |
| 6: rereads, retry, resume, unchanged file bytes | L1 recording-provider and filesystem assertions | Inspected and rerun lifecycle cases pass |
| 7: fallbacks and actual selected identity | L1 launch argv plus passive JSON reports | R1-F3, R1-F4, R1-F5, R1-F6 |
| 8: inline/extracted equivalence and row locations | L1 paired fixtures and filesystem results | Existing pairs cover static cases; R1-F1/R1-F2 expose missing combinations |
| 9: preview, validation, reference and command decisions | L1 public check/preparation plus a few CLI wiring cases | Agreement fixtures pass; findings identify views outside their coverage |
| 10: suites, terminal-backed behavior, docs/prompts | L1 for state/launch; L2 for terminal stream ownership | Log records full changed-area L1/lint and tmux L2; focused review runs above. Docs must change with repaired exceptions |
| 11: one builder and one shared merge | Source audit plus L1 boundary tests | Common builder exists; R1-F1/R1-F3/R1-F5 bypass its result |

This fix makes no new keyboard-encoding or mouse-input promise, so Level 3 is not required. The Level-2 stream ownership extension is declared and the implementation log records its required tmux run. Cross-OS evidence is left to CI and does not block this review. Broad suites already recorded by the implementer were not repeated merely to duplicate passing evidence.

### Reported slow tests

No review-run test reached five seconds on Linux. The implementation's reported Windows/WSL measurements are repeated here as informational evidence; none is a readiness finding.

| Test or reported group | OS | Before → after; isolation measurements | Recorded attempts |
| --- | --- | --- | --- |
| `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does` | Windows | Part of 634 overlapping slow cases → 6.22 s in separate package run; individual time not listed | Separate rigs/rerun sequentially; no production/test edit |
| `doctor::a_retired_register_entry_is_fixed_and_a_second_fix_changes_nothing` | Windows | Phase 4: 7.3 s overlapping, 4.9 s alone, 5.7 s package; final package 5.80 s | Contention measurements and separate rig runs |
| `dry_run_body_mode::rejected_standalone_task_group_does_not_register` | Windows | Phase 4: 6.8 s overlapping, 5.3 s alone, 5.0 s package; final package 5.22 s | Same |
| `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt` | Windows | Phase 4: 8.4 s overlapping, 5.5 s alone/package; final package 5.48 s | Same |
| `dry_run_body_sections::task_file_references_rewritten_sequence` | Windows | Phase 4: 7.0 s overlapping, 5.4 s alone, 5.3 s package; final package 5.36 s | Same |
| `registrations_command::setup_and_doctor_fix_keep_the_format_4_registration_publish_installed` | Windows | Phase 4: 6.1 s overlapping, 4.6 s alone, 5.2 s package; not among final five | Measurement only in Phase 4 |
| 85 remaining CLI tests, individual names not supplied | WSL2 | 1096 overlapping slow cases → 85 in separate package run; slowest 12: 7.4–11.8 s package, 2.0–4.5 s serially | First isolate representative tests, then rerun rigs sequentially; no code edits |
| `dry_run_root_probe::body_then_prompt_nonzero` / `body_then_prompt_fails_at_the_body` | WSL2 / Windows | 13.0 s overlapping → 3.98 s alone / 17.4 s module → 4.56 s alone | Representative contention measurements |

The original catalog-template slow test was split into shards, and the original early-catch multi-entry test was split by entry point; their subsequent runs were recorded below five seconds. The shared-type baseline's WSL measurements were 6.0/5.8 s with overlapping rigs and below five separately. These recorded attempts close the slow-test reporting obligation. The log lacks individual names and measurements for all 85 final WSL cases; that is a record limitation, not a new finding. Its claim that every listed module was untouched was corrected because `dry_run_later_state.rs` is changed by this fix.

## Implementation decisions (informational)

Every item below can be accepted or repaired without interrupting the author. Rows marked with a finding need that ordinary repair, not approval. The spec supplies concrete author rulings and limited implementation discretion; it contains no blanket permission to retain conflicting behavior.

| Decision or deferred work | Review disposition |
| --- | --- |
| Initially defer ordinary include-origin propagation because of graph/cache risk | Later completed for already-inherited values; preserve existing direct-authored Darkmatter compatibility. Corrected the historical entry to distinguish these cases |
| Hosts label input tiers; use existing override inputs rather than a separate API per tier | Keep; representation is internal and preserves the intended contract |
| Omit authored-value entries from the winner map | Keep; absence can mean authored when retained alongside the actual prepared document; R1-F2 repairs later reconstruction |
| Expose root isolation in composition reports | Keep; sender authority is needed downstream |
| Use Claudine layered invocation overrides instead of Darkmatter's setter-plan type | Keep the representation; it must still retain all invocation values, including R1-F4 |
| Use the registered contract for whole-YAML sender isolation | Keep; required sender authority |
| Land the builder before migrating callers | Completed staging choice |
| Resolve unrecorded explicit call inputs beside the call | Keep for newly authored inputs; never substitute it for a known inherited source |
| Drop null invocation setters | Repair under R1-F4 |
| Let empty child models recover an inherited model | Repair under R1-F5 |
| Retain raw enclosing provider/model lookup to preserve explanations | Repair under R1-F3; explanations do not justify changing selected values |
| Rebuild unprepared scope origins from equality and fallback-key annotations | Repair under R1-F2. Runtime write records already fix the separately claimed equal-write limit |
| Reuse resolved invocation values within frontmatter-free inline scopes | Keep; preserves lexical-scope behavior and command approval agreement |
| Preserve runtime writes above setters for the invoked document's own reads | Keep; the spec changes parent-to-child passing, not existing in-document write semantics |
| Recover invocation setters from labeled layers, capturing separately after runtime replacement | Keep if faithful to invocation priority; no additional signature churn required |
| Plan value-independent referenced lists from authored root values to retain better error locations | No standalone finding: the schema-slot probe was not admitted, and separate root/nested reference controls correctly composed a parent's expression-derived numeric input before child validation |
| Represent an explicit clear as a present null rather than removing the key | Keep; matches the common clear/fallback mechanism |
| Join registered isolation with preparation isolation, at an extra schema lookup | Keep; no demonstrated performance harm and no standalone performance study required |
| Keep optional sender snapshots and reconstruct bare contexts | Keep for existing contexts, provided production calls honor the rule; do not require a public API refactor solely for fixtures |
| Keep shared runtime writes across proxy adoption, marking them handed off | Keep; lifecycle tests demonstrate child-first behavior without losing sequence publication |
| Make invocation provider/model flags outrank prep inputs | Already specified; no renewed author review |
| Forward first-hop explicit values at inherited priority on later hops | Already specified; no renewed author review |
| Do not resend a task's own fallback options as a new lifecycle call's explicit options | Keep; the new call passes the sender's effective state and scoped defaults |
| Carry prep-to-sequence inputs on `SharedComposeArgs::handed` | Keep; existing entry path can transport the captured layers |
| Compare captured requests/handoffs by object identity | Keep; no production value-comparison contract was identified |
| Defer passive preview tests from Phase 3 to Phase 4 | Completed for passive behavior; spec explicitly forbids following lifecycle handoffs |
| Move root-selected rows' direct references, implicit write targets, and diagnostic ownership to their source file | Keep; follows row ownership and the author's file-context ruling |
| Accept malformed prompt fallback declarations and retain later CLI-only admission | Repair under R1-F6; no schema-language redesign or new error code is needed |
| Preserve ordinary Darkmatter direct-authored inclusion origins | Keep as compatibility expressly required by the spec |
| Preserve inclusion `set.KEY=null` allowing ambient inheritance to fill the key | Keep as existing Darkmatter inclusion semantics |
| Mark all prepared lower-layer data, including fallbacks, inert on reread | Keep; prevents command-shaped data being executed again |
| Record equal initialization writes in the CLI contexts rather than changing library inference everywhere | Keep; verified runtime-write control passes. Preserve existing in-document event persistence |
| Replace only inherited/default layers at root references | Repair under R1-F1 |
| Place inline-container defaults ahead of enclosing defaults | Already follows nearest-scope fallback order; keep |
| Passive preview describes the router and does not follow its target | Already specified; keep, and distinguish this from passive sequence input prediction |
| Clear agent/model explicitly between the PR commit and push stages | Keep; prevents forwarding the commit stage's provider-specific model into another provider |
| Document root initialization precedence as an exception | Remove with R1-F1; it is not authorized by the spec |
| Keep a one-line model-precedence migration note | Keep; useful and cheap to change |
| Put the common precedence section outside proxy-specific documentation | Keep; it describes every call type |
| Test live shipped review targets through a temporary prompt-tree copy and recording provider | Keep in the opt-in prompt binary; ordinary tests use frozen fixtures |
| Exclude supplier wording/tier from the inherited-value byte identity while including resolution contexts | No demonstrated byte-identity defect; keep |
| Leave the historical timeline unchanged | Keep; historical records are not rewritten to current conventions |
| Leave the admitted-owner reread `.ok()` fallback | No realistic failing input established in this review; no speculative repair requested |
| Defer docs, caller-skill publication, broad boundary tests, L2, and cross-OS checks to planned later phases | Log records completion and publication; no remaining author decision |
| Limit dependent testing to affected consumers and reuse passing evidence | Keep; repository verification policy already decides this |
| Leave unrelated live-prompt failures and legacy missing completion references | Log reports reproduction without this fix's prompt changes; not made findings solely from that report |
| Leave shared recipe filter-quoting defects outside this implementation | Retain reported limitation; review used canonical slices and did not independently reproduce those shared-tool defects |
| Stop further Windows/WSL slow-test investigation after recorded attempts | Keep under the explicit two-attempt reporting rule; measurements above remain informational |

The implementation log was corrected in place, with dated verification notes, for the final include-origin behavior, the runtime equal-write origin behavior, the valid default in the existing null-agent test, and the changed slow-test module. These record corrections are not additional findings. The spec and its frontmatter were not edited.

## Repair

> **started at:** 2026-12-08T23:30:13-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Root reference execution promotes parent runtime writes above child values. Class: when entering a child document, a caller keeps its own above-document layers (runtime writes, overrides) instead of using the child's complete built inputs, so parent writes outrank the child's authored values in its prepared state and in decisions about its rows. Scans: `rg -n "build_child_inputs" claudine/lib/src claudine/cli/src` (39), `rg -n "runtime\.mutations\|mutations_with_sources\|isolate_mutations"` over sequence lib/cli (33), `rg -n "caller_setters" claudine/lib/src/composition/sequence/preflight` (32) | fixed | All 20 child rows closed; slices: `sequence_referenced_state` 212+, `root_runtime_writes` 26, `dry_run_later_state` 149, `dry_run_root_independent` 172, `dry_run_task_turn_writes` 240, `initialize_state_matrix` 120, `dry_run_check` 154, `sequence_shell_templates` 322, lib preflight 248+132+84; `just lint` clean |
| R1-F1.1 | Root whole-document reference, row composition and command admission: root writes `rank: 8`, child authors `rank: 1`; child reads 1 and approved command runs | fixed | `judge_referenced_root_document` uses the builder's complete layers with only the child rows' own writes on top. `root_runtime_writes::a_root_referenced_documents_rows_keep_its_value_over_a_root_initialize_write` (expects `RANK=1, GUARDED, COLOUR=red, AFTER=5, WRITTEN`) failed before with "approved as `echo RANK=1` … now reads `echo RANK=8`"; schema variant `…is_judged_by_its_own_value_not_a_root_initialize_write` failed with `/rank` wrong type before, passes now |
| R1-F1.2 | Root whole-document reference, row guard `when: rank == 1`: row runs | fixed | Root-reference rows evaluate `when:` after the child is judged, against its prepared values (no root overrides); `GUARDED`/`WRITTEN` rows of the R1-F1.1 test. `PreflightGraph::authored_document` removed (sole caller was the guard) |
| R1-F1.3 | Nested whole-document sequence call: child reads 1 (reviewer: clean) | clean | New nested twin `a_nested_documents_rows_keep_its_value_over_a_root_initialize_write`; `sequence_referenced_state` 205 tests pass |
| R1-F1.4 | Static root reference without the write: child reads 1 (reviewer: clean) | clean | `a_root_reference_rows_read_their_documents_values_not_the_roots` passes |
| R1-F1.5 | Empty referenced-document schema admission: authored child value wins (reviewer: clean) | clean | `an_empty_root_referenced_document_keeps_its_authored_value_over_a_root_initialize_write` passes |
| R1-F1.6 | Lifecycle `proxy`/`prep`: target value wins (reviewer: clean) | clean | `lifecycle_handoff_state` 57/57 |
| R1-F1.7 | Shared root `RuntimeState` laid over a root-referenced child's task state at command fill/approval/call layers (`task/templates.rs` `prepare_primary_template`, `task/mod.rs` `verify_preflight_approvals`/`call_layers`, `task/group.rs`); root writes must become inherited at the boundary while the child's own later writes stay live | fixed | `run_sequence_steps` isolates the root's writes (`isolate_mutations`, now public) while a referenced document's rows run and republishes the rows' writes afterwards; disabling the isolation fails three new tests, including the prompt-row test of R1-F1.12 |
| R1-F1.8 | Preflight seed for an entered root reference re-extends `caller_setters` (setters + root writes) over the folded child values (`preflight/mod.rs` `seed_steps`); only invocation setters belong above the child | fixed | `seed_steps` no longer adds root setters-plus-writes above an entered child (seed held `rank: 8` before; `prepared_view` masked it). Lib tests `a_root_reference_binds_its_own_value_over_a_root_initialize_write` (`echo 1 red`), `a_root_reference_binds_a_setter_over_its_own_value` (`echo 3 red`) |
| R1-F1.9 | Passive report (`wrap/sequence/mod.rs` `preflight_values` → `document_check` `caller_layers`) flattens root writes into setters for the referenced child; preview must agree with execution | fixed | Real-run preflight report names an inherited root write as the lifecycle `set` (`a_preflight_report_names_an_inherited_root_write_as_the_write`). Passive dry run decides deferral per document: before it printed `RANK={{ rank }} [not evaluated]` and "not checked"; after it previews `RANK=1` and a `number(max(0))` schema reports `/rank`. Tests `a_dry_run_previews_a_root_referenced_documents_own_value_over_a_root_initialize_write`, `…_judges_…_by_the_prompts_schema`, control `…_leaves_a_root_initialize_write_a_referenced_document_inherits_unchecked`, `…_previews_a_root_rows_prompt_value_over_a_root_initialize_write` |
| R1-F1.10 | Discovery/plan `whole_reference_layers` builds the reference call through the builder; root writes stay inherited (sweep: likely clean) | clean | Runtime writes arrive with Data origin and become inherited, never setters; confirmed by the R1-F1.8 lib tests |
| R1-F1.11 | Preflight `whole_reference_call` replaces caller layers with builder output (sweep: clean apart from R1-F1.8) | clean | `whole_reference_call` builds correct layers; the only defect was the seed extension fixed in R1-F1.8 |
| R1-F1.12 | Provider prediction defers keys the root runtime-writes for entered child rows (sweep: conservative defer, likely clean) | clean | `a_root_referenced_documents_prompt_row_reads_its_value_and_agent_over_root_writes`: root writes `agent: codex`, child authors `goose` → goose launches with `RANK=1 COLOUR=red`; `sequence_task_providers` 97/97, lib `preflight::providers` 32/32 |
| R1-F1.13 | `document_check/inputs.rs` reports root-written keys as not checked; its comment says writes read "as setters for every owner" | fixed | Stale comment in `document_check/inputs.rs` rewritten (root writes are inherited for a referenced owner); no behavior change there |
| R1-F1.14 | Template fill `owner_values` for a root-referenced document under builder call layers (sweep: likely clean) | clean | Template-fill tests incl. `a_root_referenced_template_reads_its_own_property_over_a_root_initialize_write` pass |
| R1-F1.15 | Docs: remove the root-initialize exception in `claudine/docs/topics/flow-control/sequences.md`, correct its template-precedence list, the repo skill's root-reference description, and caller skill wording | fixed | `sequences.md` exception removed and replaced by an example; template-precedence list limits root-write priority to the root itself; dry-run section updated; caller skill `use-claudine/sequences.md` published; repo skill updated |
| R1-F1.16 | Found late: preflight report layered root writes over a captured setter for called prompt documents, disagreeing with execution | fixed | Report now builds caller inputs as the run does (setters as captured, root writes inherited). Repro `rank=3`, root writes 8, `p.md` authors 1 with `number(max(2))`: run refused `3` from the setter while the report showed no `/rank` error; now both agree. Tests `a_prompt_row_reads_a_setter_the_root_rewrote_as_captured`, `a_preflight_report_reads_a_setter_the_root_rewrote_as_captured` |
| R1-F1.17 | Found late: library walk (`check.rs` `with_scopes`) marked a `with:` reading a root-written key late even when the document authors the key | fixed | Walk records root-written keys a step's document decides and evaluates `with:` with them lifted (new Darkmatter `PassiveSession::lifting_written`); post-walk step no longer marks them late. Before `LABEL={{ label }}` + "known only when the task runs"; after dry run and real run both `LABEL=r1` (referenced and nested); control unset stays late |
| R1-F1.18 | Found late: a root `start` write deferred the key for every document in the dry run | fixed | Real run: root `start` write reaches a referenced document beneath its own value (`RANK=1`). Key set renamed `written_beyond_root_entry` covers `initialize` and `start`; dry run now previews `RANK=1` and `with:` evaluates `r1`; control unset stays deferred. `root_runtime_writes` 22/22 at that point |
| R1-F1.19 | Found late: shell row reading a key only the root's `start` writes is refused at preflight | clean | Shell rows reading a key only a runtime `set` writes (root `start`, container `start`, earlier `side_effect`) are refused as `parameters/missing` by documented rule: `docs/topics/flow-control/sequences.md` Phase 1 static preflight (only `seq.outputs`/`loop`/`group` and derived runtime values are late), `docs/topics/pre-flight-checks.md` Missing Values, `lifecycle.md` (`start` fires after preflight). Same code on `main` (`git show main:…/preflight/mod.rs`); not a regression. Pinned by four `root_runtime_writes` tests (real and dry run, inline and referenced) |
| R1-F1.20 | Found late: cross-OS run — macOS-only failures of five new tests from a path-spelling comparison in the passive check | fixed | `root_write_reaches_call` (`document_check/mod.rs`) compared `source.context().source_path()` with `root.resolved_path` as raw paths, so on macOS (`/var` → `/private/var`) a root write looked like another document's value; both comparisons now use `biscuit_file::canonicalize_simplified`. Test expectation in `sequence_supplier_origin.rs` now uses the resolved cwd. Reproduced on Linux with `TMPDIR` behind a symlink (three tests fail with the fix reverted); macOS targeted run 69/69, full macOS `claudine-cli` rerun 8995/8995; `os` skill (`macos.md`) gained the Linux reproduction note |
| R1-F2 | Sequence snapshots reconstruct file origins incorrectly from equal values. Class: the supplier of a value is inferred by comparing the value with what the sender received instead of being carried from the recorded source. Scans: equality patterns over `claudine/lib/src claudine/cli/src darkmatter/lib/src` excluding tests (28 hits, 13 composition-related), `rg -n "Sender \{" claudine/lib/src` (12, 9 non-test), `rg -n "taken_fallbacks\(\)"` (7 non-test) | fixed | All 26 child rows closed; slices `sequence_referenced_state` 225, `dry_run_later_state` 149, `dry_run_task_turn_writes` 240, `composition::sequence::task` 279, preflight lib 545, origin slices 54, `runtime_state`+`child_inputs` 57, `sequence_schema` 35; `just lint` clean |
| R1-F2.1 | Root reference → prompt preparation, mixed-origin mapping: spec beside root, notes beside child | fixed | `of_state` now takes the scope's authored frontmatter; setters/`with:` take their supplier, scope-authored leaves resolve from the scope, leaves left to the sender keep its recorded per-leaf source. `sequence_supplier_origin::a_root_reference_passes_each_mapping_leaf_from_its_writer`: prompt holds ROOT-SPEC and CHILD-NOTES (never CHILD-SPEC/ROOT-NOTES); dry run 0 errors |
| R1-F2.2 | Nested reference → prompt preparation, mixed mapping: separate supplier directories | fixed | `sequence_supplier_origin::a_nested_reference_passes_each_mapping_leaf_from_its_writer` |
| R1-F2.3 | Group leg → referenced sequence → prompt, mixed mapping: separate supplier directories | fixed | `sequence_supplier_origin::a_group_leg_passes_each_mapping_leaf_from_its_writer` |
| R1-F2.4 | Root reference → prompt, child authors the same scalar as parent: child file | fixed | `sequence_supplier_origin::…_child_that_rewrites_the_same_text_supplies_its_own_file` (root reference) → CHILD-SPEC; control `…_child_passes_on_the_roots_file` → ROOT-SPEC |
| R1-F2.5 | Nested reference → prompt, same equal scalar: child file | fixed | Same pair for nested reference and group leg → CHILD-SPEC / ROOT-SPEC control |
| R1-F2.6 | Two lifecycle proxies → prompt, mixed mapping (reviewer: clean) | clean | `lifecycle_handoff_state` + `sequence_child_inputs_agreement` 73/73 |
| R1-F2.7 | Two returning prep calls → prompt, mixed mapping (reviewer: clean) | clean | `lifecycle_prep`, provenance and precedence slices 127/127 |
| R1-F2.8 | Nested sequence runtime write of the inherited scalar: writer becomes supplier (reviewer: clean) | clean | `sequence_referenced_state` 42 + 183 pass; `with_runtime_write` records every write |
| R1-F2.9 | Shared builder with a prepared sender (reviewer: clean) | clean | `composition::child_inputs` 27/27 incl. mixed-mapping and two-hop public preparation tests |
| R1-F2.10 | Darkmatter local inclusion and file projection (reviewer: clean) | clean | Darkmatter not touched by this repair; `inherited_frontmatter::` 14/14 |
| R1-F2.11 | `DocumentInputSnapshot::of_state` override branch: an equal child scalar takes the received override's tier/supplier | fixed | Override branch no longer compares: an override always outranks the scope's frontmatter; `scope_snapshots::a_with_value_outranks_the_scopes_own_equal_value` |
| R1-F2.12 | `of_state` inherited branch: one added leaf breaks equality and inherited leaves lose their sources | fixed | `scope_snapshots::a_leaf_the_scope_adds_to_an_inherited_mapping_…` keeps inherited leaf sources |
| R1-F2.13 | `of_state` received `data_defaults` branch: equal authored value recorded as a fallback | fixed | `scope_snapshots::a_received_fallback_the_scope_also_writes_is_live_…` |
| R1-F2.14 | `of_state` sender's own `default-values` branch: same shape | fixed | `scope_snapshots::the_scopes_own_default_values_entry_is_a_fallback_only_…` |
| R1-F2.15 | `taken_fallbacks()`/`owning()` top-level patch loops (`caller_values.rs`, `sequence/document.rs`, `preflight/inputs.rs`, `preflight/mod.rs`, `task/mod.rs`) repairing R1-F2.13/14 by top-level key only | fixed | `owning`/`taking_fallback`/`taken_fallbacks` patch loops removed at all five sites; authored map (`PreflightTask::sender_authored`, `InputOwner.authored`) distinguishes a taken fallback from an equal authored value (R1-F2.13/14 tests) |
| R1-F2.16 | `RuntimeState::own_snapshot` hides a post-handoff mutation equal to the handed-off value: a proxy target that rewrites the same file string keeps the source's context | fixed | `hand_off` records handed keys, not values; any later write clears the key; `runtime_state::tests::a_write_after_a_hand_off_is_the_writers_even_at_the_handed_value` |
| R1-F2.17 | Lifecycle executor `child_inputs`: an equal live write is dropped rather than taking over as supplier | fixed | Every `set` reaches the runtime cell, which records it regardless of equality; the preflight `blocked` context now gets a cell; the live-state difference check remains only for values not written by `set`. Existing `a_same_value_set_in_initialize_…` passes; executor `runtime_set` + `break_prep` 49 pass |
| R1-F2.18 | Loop container action write counted as changed only when unequal to frontmatter | fixed | Every key a loop action names is recorded as written; `sequence_supplier_origin::a_loop_action_that_rewrites_the_inherited_text_…` failed with the old equality filter and passes now |
| R1-F2.19 | Loop `as_layered_overrides` infers Authored vs Data from equality with a caller setter | fixed | `LoopIterationContext::produced` marks the loop's own keys as data; `looping::types::tests::a_produced_value_equal_to_an_authored_setter_is_data`; looping slices 70 + 139 |
| R1-F2.20 | CLI compose `caller_input_records` takes a handed record's origin when raw values are equal | fixed | Handed values keep their record; new `records_after_collection` gives interactively typed values the launch directory even when text matches; `compose::tests::records_after_collection_follow_identity_not_text` |
| R1-F2.21 | `task/mod.rs` `mutation_delta` compares value and source (sweep: clean) | clean | `mutation_delta` compares value and source together, only detecting change |
| R1-F2.22 | `task/sequence.rs` `sequence_values_with_writes` value-only dedup without sources (sweep: clean) | clean | `sequence_values_with_writes` decides applied values, not suppliers |
| R1-F2.23 | `task/sequence.rs` reads carried tier (sweep: clean) | clean | Reads recorded tier and sources |
| R1-F2.24 | `preflight/reapproval.rs` changed-variable list for messages (sweep: clean, diagnostic only) | clean | Feeds only the diagnostic's changed-variable list |
| R1-F2.25 | Darkmatter `compose/util.rs` compares recorded `ValueSource` tier/context (sweep: clean) | clean | Compares recorded `ValueSource`s |
| R1-F2.26 | Consumers of the reconstructed snapshot: root reference (`whole_reference_layers`), root lifecycle sender (`root_call_sender`), task runner (`call_layers_with_writes`, including group legs), preflight whole-reference, task walk, nested sequence, Markdown sequence, shared `sender_snapshot`/`sender_fallbacks`, passive `preflight/inputs.rs` `call_layers` must all read carried sources | fixed | All snapshot builders pass the authored map; `a_{root,nested}_reference_reports_the_roots_missing_file`: real run and dry run both report `transclude/missing-file` for the root's `spec.md` and never read the child's; dry-run agreement asserted in every route test |
| R1-F3 | Provider selection revives cleared or isolated state through root references. Class: a provider/model selection fallback, or its explanation, reads raw frontmatter of an enclosing document instead of the folded, admitted input layers. Scans: `rg -n "enclosing\|raw_hint\|document\.model\|document\.agent\|\.get\(\"agent\"\)\|\.get\(\"model\"\)" cli/src lib/src` excluding tests (194, mostly unrelated loop/group wording), `rg -n "consulted\|\.enclosing"` (60) | fixed | All 19 child rows closed; slices `sequence_masked_providers` 21, `sequence_task_providers` 97, `dry_run_check` 154, `dry_run_interactive_session`, `sequence_planned_model`, `commands::wrap::sequence`, `commands::document_check`, `loop_control`, `lifecycle_handoff_state`, `sequence_referenced_state`, lib preflight providers 35 pass; three `dry_run_check` fleet snapshots and `docs/cli/sequence.md`/`execution-flow.md` updated; `just lint` clean |
| R1-F3.1 | Referenced root's direct prompt task, explicit null, no fallback: missing provider, no launch | fixed | Removed `enclosing_target` and the wrapper route in `collect_sites`/`visit` (`SelectionSite.enclosing`/`consulted` gone); missing tasks become `Unresolved { NoAgent }` with their own folded hints. `sequence_masked_providers::root_reference_direct_task_with_a_null_agent_is_missing_a_provider`: exit 1, no launch, `agent/missing` (launched Claude before) |
| R1-F3.2 | Nested sequence inside that root reference: missing provider | fixed | `root_reference_nested_task_…` failed before, passes now |
| R1-F3.3 | Group leg inside that root reference: missing provider | fixed | `root_reference_group_leg_…` failed before, passes now |
| R1-F3.4 | Root reference with isolated sender agent: missing provider | fixed | `root_reference_with_a_sender_isolated_agent_is_missing_a_provider` failed before, passes now |
| R1-F3.5 | Passive `--dry-run --json` projection: located missing-provider result | fixed | Passive copy of raw-root hints removed (`document_check/tasks.rs::task_hints`, `selection.rs::TaskHints::Task`); `root_reference_preview_reports_the_missing_provider`: exit 2, `agent/missing`, no `models` row names Claude |
| R1-F3.6 | Direct root task, nested task, group without root extraction (reviewer: clean) | clean | `root_{direct_task,nested_task,group_leg}_with_a_null_agent_is_missing_a_provider` pass |
| R1-F3.7 | Lifecycle proxy and prep (reviewer: clean) | clean | `a_{proxy,prep}_with_a_null_agent_masks_the_targets_and_routers_agent` pass (target authors Goose; Codex stubs hang under the recorder) |
| R1-F3.8 | Explicitly declared fallback `default-values.agent` still selects (reviewer: clean; keep) | clean | `empty_hint_with_null_inherits` and `sequence_task_providers` 97/97 pass; control `root_reference_task_inherits_the_roots_agent` (unmasked agent still selects Claude in run and preview) |
| R1-F3.9 | Raw enclosing `model` at launch with agent and model cleared: no `--model parent-model`, no launch | fixed | `root_reference_masked_agent_and_model_launch_nothing` launched Claude with `parent-model` before; `…masked_model_is_not_forwarded_beside_a_declared_fallback` launches the declared fallback without `parent-model` |
| R1-F3.10 | `providers.rs` `visit` sequence branch puts a nested sequence's raw frontmatter ahead of outer hints, ignoring a call's `with: {agent: null}` on that nested document | fixed | `a_null_call_masks_a_nested_documents_own_agent_inside_a_root_reference` launched Goose before, now missing provider |
| R1-F3.11 | `providers.rs` `select_target` missing-provider branch builds unresolved state/picker plan from raw `site.enclosing` | fixed | Missing-provider branch reports `NoAgent` and builds the picker from combined hints, not `site.enclosing.first()` |
| R1-F3.12 | `document_check/tasks.rs` `root_hints`/`task_hints`: passive preview's copy of raw enclosing hints | fixed | Raw-root copy in the passive check removed; R1-F3.5 test shows preview and run agree |
| R1-F3.13 | `preflight/mod.rs` deferred-target advisory reads `state.data().get("agent")` without the sender's isolation filter | fixed | Deferred-target advisory honors sender isolation for live `agent`, fallback and runtime evidence; `a_sender_isolated_agent_leaves_a_deferred_target_unverifiable` fails without the fix; control `a_sender_agent_verifies_a_deferred_target` |
| R1-F3.14 | Nested body steps without `body_provider` read the nearest raw sequence (sweep: inline-list-only, likely clean) | clean | Only an inline list (same lexical scope, no call to mask) reaches the no-prediction body path: YAML body steps fail as not Markdown, Markdown rows refuse nested `sequence`, called bodies read their own prediction. Regressions `a_null_call_masks_a_called_body_documents_agent{,_inside_a_root_reference}` |
| R1-F3.15 | Inherited-layer explanation names the current sequence instead of the recorded supplier (`predict_key` `HintSource`, `providers.rs` trace) | fixed | `HintLayers` carries recorded value sources; inherited hint source path names the writer; trace reads `<file> agent, inherited`; `an_inherited_agent_names_the_document_that_wrote_it` fails without the fix |
| R1-F3.16 | `target_launch.rs`/`task_run.rs` carry the model handed down by `enclosing_target`; comments describe an enclosing-document fallback | clean | No raw enclosing model reaches these launch paths; comments in `target_launch.rs` and `task_run.rs` now say "inherited" |
| R1-F3.17 | `task_run.rs`/`iterate.rs`/`sequence/mod.rs` root's own raw hints when a site has no selection (sweep: root has no sender, likely clean) | fixed | Root has no sender (clean part). Pre-review message now built by `review::review_message` from the first unresolved site's folded state, naming its owning document via `providers::selection_document`; `review/tests.rs`: masked referenced task no longer reports the root's invalid agent, nested `inner.yaml` `agent: nope` is now named (was silent) |
| R1-F3.18 | Found late: trace labelled a Markdown body call's `with: {agent: null}` as an `agent=` setter | fixed | New `HintLayer::CallInput` (ranks as setter via `ranks_as_setter()`, selection unchanged) labels a body call's `with.agent`; dry-run trace `with.agent: names no provider (null)`; CLI `agent=null` still traced as `agent= setter`; tests in `sequence_masked_providers` |
| R1-F3.19 | Found late: body-call `with: {agent: []}` versus prompt-task `with.agent: []` admission differ | clean | Admission policy, not selection: a body call's `with.agent: []` is carried as before while a prompt task's `with.agent: []` is refused as an empty agent list; both behaviors predate this branch, selection reads the admitted value in both cases, and the spec keeps existing admission rules |
| R1-F4 | Null invocation setters disappear at child calls. Class: an explicitly supplied higher-priority null is discarded before layering, so a lower layer wins instead of clearing to fallback. Scans: `rg -n "is_null\(\)\|Value::Null" claudine/lib/src/composition claudine/cli/src/commands` (243; 106 non-test), `rg -n "is_null\(\)"` same paths (58; 46 non-test, 6 near setter/override/caller), `rg -n "invocation" child_inputs.rs` (27) | fixed | All 27 child rows closed; slices `composition::child_inputs`, preflight providers, `null_invocation_setter`, `sequence_task_providers` 152/152 plus handoff, referenced-state, dry-run, looping and harness slices passed; `just lint` clean |
| R1-F4.1 | Initialize proxy: `TOPIC=[fallback]` | fixed | Builder carries null setters at the invocation tier; CLI `null_invocation_setter::an_initialize_proxy_target_falls_back` passes (`just test-slice` over `null_invocation_setter`) |
| R1-F4.2 | Returning prep: `TOPIC=[fallback]` | fixed | `null_invocation_setter::a_returning_prep_target_falls_back` |
| R1-F4.3 | Direct prompt task: `TOPIC=[fallback]` | fixed | `null_invocation_setter::a_direct_prompt_task_falls_back` |
| R1-F4.4 | Nested inline sequence task: `TOPIC=[fallback]` | fixed | `null_invocation_setter::a_nested_inline_sequence_task_falls_back` |
| R1-F4.5 | Group prompt leg: `TOPIC=[fallback]` | fixed | `null_invocation_setter::a_group_prompt_leg_falls_back` |
| R1-F4.6 | Root whole-document reference: `TOPIC=fallback` | fixed | `null_invocation_setter::a_root_whole_document_reference_falls_back`; printed `SHOWN=child` before the fix, `fallback` after |
| R1-F4.7 | Provider prediction and actual selection: invocation `agent=null` clear survives both | fixed | `sequence_task_providers::empty_hint_setter_null_clears_the_documents_agent_to_the_fallback`, `empty_hint_setter_null_outranks_with`, `empty_hint_setter_null_without_a_fallback_is_missing_a_provider` (reports `agent/missing`); preflight providers tests `a_caller_setter_outranks_task_with` (assertion inverted), `an_empty_agent_hint_is_missing_a_provider_or_a_located_failure` |
| R1-F4.8 | Non-null invocation value outranks `with:` (reviewer: clean) | clean | Control: `null_invocation_setter::a_non_null_setter_outranks_with`, `child_inputs::tests::a_non_null_invocation_setter_still_outranks_with` pass |
| R1-F4.9 | `with.topic: null` without setter masks and leaves fallback (reviewer: clean) | clean | Control: `child_inputs::tests::a_null_with_value_without_a_setter_masks_and_leaves_the_fallback`, `lifecycle_handoff_state::a_null_with_value_clears_the_key_and_leaves_the_fallback` pass |
| R1-F4.10 | Passive preview fallback branch (`document_check/preview.rs` `setter_decides`) filters null setters | fixed | `setter_decides` counts a null setter and the fallback branch keeps null setters; `null_invocation_setter::a_dry_run_preview_of_the_invocation_document_falls_back` showed `TOPIC=[child]` before the fix |
| R1-F4.11 | `InvocationInputLayers::from_layers` recovers setters only from `Invocation`-tier keys; null keys must also carry that tier | fixed | Builder records a null setter at `SourceTier::Invocation`, so `from_layers` recovers it; `child_inputs::tests::a_null_setter_is_recovered_from_built_layers_and_clears_the_next_call` |
| R1-F4.12 | Prediction `predict_provider`/`predict_key` reads `call.set_overrides` (sweep: clean once builder fixed) | clean | No filter of its own: a null `CallerSetter` hint becomes `Static{null}` → Missing with fallback lookup; covered by the R1-F4.7 prediction tests after the builder fix |
| R1-F4.13 | `CliPrepRunner::run`/`PrepCall.inputs` carry built layers (sweep: clean downstream) | clean | `CliPrepRunner::run` forwards `call.inputs`, which now carries the null; proven by the R1-F4.2 test |
| R1-F4.14 | Proxy handoff and root reference via `from_layers` → builder (sweep: clean downstream) | clean | `caller_values.rs` handoff and `sequence/document.rs` go through `from_layers` → builder; proven by the R1-F4.1 and R1-F4.6 tests |
| R1-F4.15 | `phase1c.rs` root-layer invocation capture keeps null keys (sweep: clean) | clean | `from_caller_overrides` keeps null keys as authored setters; invariant read in code, exercised by the R1-F4.6 root-reference test |
| R1-F4.16 | Lifecycle executor `child_inputs` with no sender uses `InvocationInputLayers::new` with no setters; check reachability with setters | fixed | Reachable: a `prep` in the loop gate and in a preflight `blocked` dropped every setter. Loop gate now gets a sender from new `CallSender::holding`; `emit_preflight_blocked_and_finalize` takes a sender (runner, pipeline, staged boot, staged cancel). Tests `a_loop_gate_prep_target_reads_the_invocations_setter`, `a_preflight_blocked_prep_target_reads_the_invocations_setter` (both read `TOPIC=[child]` before) |
| R1-F4.17 | `apply_model_input` honors a null explicit record (sweep: clean) | clean | `apply_model_input` skips the null record, then `defined.is_null()` sets `cleared` → `ModelInput::Default`; invariant in code |
| R1-F4.18 | `inline_prompt_override` ignores a null `prompt` setter (selection-trigger semantics) | clean | Outside the class: `inline_prompt_override` decides the root's inline prompt text before composition and ignores a null `prompt` setter identically at the root and every child, so no parent-to-child layering discards it; the parity tests vary authored `prompt: null`, not setters. Not a state-passing input |
| R1-F4.19 | `document_check/tasks.rs` has-sections check ignores null setter (sweep: can only over-check) | clean | Has-sections check ignoring a null setter beside an authored section can only over-check, never skip a check |
| R1-F4.20 | `preflight/mod.rs` deferred advisory reads `with`/state, never setters (different concern) | clean | Deferred-target advisory heuristic; not an input layer. Launch uses the fixed builder |
| R1-F4.21 | `providers.rs` `hints_from_map` null hint → default-values (sweep: clean) | clean | A null hint already falls to `default-values` (spec explicit-null fallback) |
| R1-F4.22 | Null `default-values` entries dropped (spec: supplies no fallback; clean) | clean | Spec: a null entry in a fallback declaration supplies no fallback |
| R1-F4.23 | Child-authored nulls dropped so parent shows through (criterion 2; clean) | clean | Criterion 2: a child-authored null falls through to the parent |
| R1-F4.24 | `preflight/inputs.rs` keeps a `with:` null as explicit (control) | clean | Control: `with:` null stays an explicit null |
| R1-F4.25 | Tests encoding dropped null setters (`empty_hint_setter_null_leaves_the_documents_agent`, `a_caller_setter_outranks_task_with` second assertion) and docs/skill text (`flow-control-reference.md`, `cli/sequence.md`, repo `SKILL.md`, `child_inputs.rs` comments) must state the clear | fixed | Tests updated as in R1-F4.7 (old `empty_hint_setter_null_leaves_the_documents_agent` replaced). Docs: `flow-control-reference.md` (clear row, rewritten paragraph), `docs/cli/sequence.md`, repo `.claude/skills/claudine/SKILL.md`, `child_inputs.rs` comments. Caller skills had no contrary statement |
| R1-F4.26 | Found late: harness `recovery_failure_view` (`loop_control.rs`) runs catch-stack `prep` without a sender, so the target drops every invocation setter; expected: setters (including null) reach the target | fixed | `recovery_failure_view` now uses `prompt_state.sender` (retry overlay removed; empty snapshot + `InvocationInputLayers::from_layers` before a first read) and shares `prompt_state.runtime_state`. Before: target never launched (`agent/missing`). After: `null_invocation_setter::a_recovery_blocked_prep_target_falls_back_under_a_null_setter` prints `TOPIC=[fallback] COLOUR=[red] MOOD=[calm]`, `…_reads_the_invocations_setter` prints `TOPIC=[cli] …`. Slices: `null_invocation_setter|compose_retry_overlay|lifecycle_prep|lifecycle_handoff_state` 78/78, `commands::wrap::harness_orch::loop_control` 175/175 |
| R1-F4.27 | Found late: other `StackExecutionContext { sender: None }` sites (`task_run.rs` task stage and guard, wrapper passthroughs) checked for sender-less handoffs | clean | Read `task_run.rs`: the `sender: None` at the legacy task-stage stack admits only side effects (no `prep`/`proxy`), and the one in `root_step_guard` is the read-only `when:` context with `DisabledShellRunner`; `wrapper_stages.rs`/`overlay.rs` are passthrough paths without a document lifecycle |
| R1-F5 | Empty child models use a displaced inherited model at launch. Class: after the merge picks a winning value, a reader treats an empty winner as unset and reopens the inherited layer instead of passing to the normal fallback tiers. Scans: `rg -n "parse_model_hint\|parse_agent_hint\|inherited_model\|inherited"` over prepare/providers/cli commands (96, 6 relevant), `rg -n "or_else\(\|\| .*inherit" claudine` (2), hint `is_none()` scan (17), `rg -n "inherited\.(values\.)?get\("` (5) | fixed | All children closed; preflight lib tests (256), `dry_run_task_turn_writes`, `dry_run_launch_*`, `sequence_referenced_state`, `sequence_task_providers` slices pass; `just lint` clean; no other inherited agent/provider/yolo/timeout/mode reopen found |
| R1-F5.1 | Sequence prompt launch, child `model: ''`: ordinary fallback, no parent model | fixed | Removed the inherited-model retry in `apply_model_input`; `lifecycle_handoff_state` `empty_model_launch!` sequence-task row launches Codex without `--model gpt-6.2-sol` |
| R1-F5.2 | Proxy target launch: ordinary fallback | fixed | `empty_model_launch!` proxy-target row |
| R1-F5.3 | Prep target launch: ordinary fallback | fixed | `empty_model_launch!` prep-target row |
| R1-F5.4 | Passive sequence model prediction: same as launch | fixed | Removed `names_no_model` exception in `predict_key`; `a_sequence_preview_of_an_empty_task_model_names_what_the_task_launches_with` (dry run names `(codex, default)`, launch passes no `--model`) |
| R1-F5.5 | Empty list `[]` and list of empty strings: replace the parent | fixed | Launch rows for `[]` and `['']`; in-process `predict_key` tests for `''`, `[]`, `['']` against inherited `parent-model` plus nonempty control; `dry_run_interactive_session` list, list-of-empty and `MODEL`-environment rows |
| R1-F5.6 | Nonempty authored model and null controls (reviewer: clean) | clean | New `a_null_or_absent_model_takes_the_inherited_model`; existing authored, null-clear and invocation-model tests in `sequence_task_providers`, `sequence_planned_model`, `lifecycle_handoff_state`, `null_invocation_setter` and 102 CLI `model` tests rerun and pass |
| R1-F5.7 | `apply_model_input` `live` chain decides Default vs defined (sweep: clean, keep) | clean | Kept: the `live` chain treats an empty authored value as defined (not Default); only the retry after parsing was removed |
| R1-F5.8 | `record_document_scopes` lookup reads a null through to inherited (sweep: clean) | clean | `record_document_scopes` reads through to inherited only for `null` (criterion 2) |
| R1-F5.9 | `task_run.rs` `select_launch_target` keeps the planned target carrying the reopened model | fixed | Downstream of R1-F5.4: the planned target no longer carries the parent model; asserted by the R1-F5.1 launch row |
| R1-F5.10 | `target_launch.rs` retry relaunches with the planned model when document model is none | fixed | Downstream: `planned_fallback_model` copies the first attempt's model, now without an inherited one; `a_retried_task_with_an_empty_model_never_receives_the_sequences_model` shows both attempts launch without `--model` |
| R1-F5.11 | Preflight `class()` maps an empty agent setter to Missing and predicts a runtime-written enclosing agent while launch refuses | fixed | `apply_agent_evidence` no longer lets a runtime `set` fill an agent a caller setter supplied; `defer_runtime_written` treats an `agent` caller setter as winning over a runtime write (as `with:` and the `model` setter already did). `setter_over_a_runtime_agent!` in `sequence_task_providers` runs each case as a real run and a dry run, which now agree |
| R1-F5.12 | `wrap/sequence/mod.rs` `wrapper_fallback` skip of the early agent check (sweep: only skips a check) | clean | `wrapper_fallback` only skips the early `check_early_agent`; launch-time selection still refuses |
| R1-F5.13 | Deferred agent advisory (sweep: clean) | clean | Warning-only advisory row; prediction side covered by R1-F5.11 |
| R1-F5.14 | `hints_from_map` keeps `''` (sweep: clean) | clean | `hints_from_map` falls back only for `null`; `''` is kept |
| R1-F5.15 | Test `a_task_with_an_empty_hint_can_use_its_enclosing_model` encodes the defect; code comments at `prepare.rs`/`providers.rs` state it as intent; docs need "does not reopen an inherited model" | fixed | Test inverted to `a_task_with_an_empty_hint_replaces_its_enclosing_model` (`Refused(MODEL)`); defect-as-intent comments removed from `prepare.rs` and `preflight/providers.rs`; docs `docs/cli/sequence.md`, `docs/topics/composition.md` (example after the Tier table), repo `SKILL.md` |
| R1-F5.16 | Found late: invocation `agent=null` over a runtime-written agent — run refused with `agent/missing` while the dry run exited 0 as decided at launch | fixed | Same fix as R1-F5.11; two `setter_over_a_runtime_agent!` rows (root `initialize` and task document's own `initialize`) now refuse in both preview and run |
| R1-F5.17 | Found late: non-null `agent=claude` setter over a root `initialize` `set: {agent: goose}` — launch selects Claude but the dry run left the provider unchecked | fixed | Same fix; one `setter_over_a_runtime_agent!` row predicts Claude, matching launch |
| R1-F6 | Prompt fallback declarations bypass the shared shape contract. Class: a load-bearing fallback declaration that is null, the wrong type, or holds a reserved entry is coerced to "no entries" by a permissive accessor instead of refused with a typed, located error. Scans: `rg -n "default-values\|DEFAULT_VALUES" claudine/lib/src claudine/cli/src` (102; 49 non-test), `rg -n "as_object\(\)"` over prepare/child_inputs/caller_values (3), `rg -n "unwrap_or_default\(\)\|\.ok\(\)"` over child_inputs/prepare (11, none reading a declaration) | fixed | All children closed; slices `declaration_shapes` 64, dry-run/setter 176, handoff/model/tail 88, `sequence_task_providers` 92, `sequence_referenced_state` 199, task tests 247, `check_tree` 84, prepare 149 passed; `just lint` clean; docs (`sequences.md`, `frontmatter-properties.md` with `err.code` example, `flow-control-reference.md`), caller skill published, repo skill updated |
| R1-F6.1 | Public prompt preparation: null, scalar, list, reserved entry refused | fixed | Acceptance test replaced by `refused_prompt_defaults!` matrix in `preflight/tests/declaration_shapes.rs` (null, list, scalar, `{seq: 1}`), each asserting `composition.default_values_invalid`, reason, file and property. Decision: reuse the registered `SequenceDefaultValuesInvalid` (`sequence/invalid-type` / `sequence/not-allowed`) because its text and remedy are not sequence-specific and the reserved policy is the sequence validator's; rejected `parameters/*` (no not-allowed code) and a new prompt-only code (duplicate) |
| R1-F6.2 | Direct compose admission: refusal before launch | fixed | CLI `sequence_schema::declaration_shapes` rows: direct compose whole null refused at `entry.md:3:17`, reserved entry at `entry.md:3:19`; no provider launched |
| R1-F6.3 | Proxy target admission: refusal before target launch | fixed | CLI row: null proxy target refused at `target.md:3:17`; target not launched |
| R1-F6.4 | Prep target admission: refusal before target launch | fixed | CLI row: null prep target refused with `sequence/invalid-type`, nonzero exit, neither target nor caller launched |
| R1-F6.5 | Sequence prompt-task admission: refusal before launch | fixed | CLI row: null task prompt refused at preflight at `leaf.md:5:17`; no task started. Existing scalar test renamed `a_scalar_default_values_in_a_task_prompt_is_refused_before_any_task` (now refused before step one instead of at the task's turn) |
| R1-F6.6 | CLI prompt admission scalar/list (reviewer: clean) | clean | Control: direct-compose list still `parameters/invalid-type` at `entry.md:3` (schema check runs first); handoff and task scalars now refused by the shared validator with location |
| R1-F6.7 | Sequence routes public check matrix (reviewer: clean) | clean | Sequence routes matrix passes in the `declaration_shapes` lib and CLI slices (64 passed) |
| R1-F6.8 | Shared sequence declaration validator (reviewer: clean) | clean | Shared validator tests pass; `task_grammar` + `sequence_schema` lib slice 55 passed |
| R1-F6.9 | Public prompt preparation controls: valid, `{}`, null entry (reviewer: clean) | clean | `preparation_fills_a_prompts_own_fallback`; `preparation_takes_no_fallback_from_an_absent_empty_or_null_entry` (absent case added) |
| R1-F6.10 | `prepare.rs` `canonical_compose_options` root site | fixed | `canonical_compose_options` returns `Result` and reads only the map admitted by `admitted_default_values` → `validate_default_values` (now `pub(crate)`), located from held text; sequence documents stay with the grammar to avoid duplicate rows |
| R1-F6.11 | `child_inputs.rs` `defaults_declared` forwards a prompt sender's unvalidated `default-values`; doc comment claims admission | fixed | `defaults_declared` is fed only from a finished preparation, which now admits the declaration; doc comment corrected to state that invariant |
| R1-F6.12 | `preflight/mod.rs` prompt task `default-values.agent/.model` prediction coerces malformed declaration | fixed | `predict_provider` refuses a malformed declaration instead of predicting no fallback; proven by the task-prompt CLI rows (R1-F6.5) |
| R1-F6.13 | CLI `providers.rs` `hints_from_map` coerces via `as_object` and does not drop null entries | fixed | `hints_from_map` drops null entries; its inputs are grammar-admitted sequence frontmatter or prediction hints without a declaration. A null hint already parsed as none, so no observable change and no separate test |
| R1-F6.14 | `compose/prep.rs`, `document_check/selection.rs` presence checks only (sweep: clean) | clean | Presence-only checks; the preparation behind them now refuses malformed shapes |
| R1-F6.15 | `caller_values.rs` `defaults_at` on grammar-validated sequence maps (sweep: clean) | clean | `defaults_at` only receives sequence frontmatter/task options the grammar validated (R1-F6.7/8) |
| R1-F6.16 | `preflight/mod.rs` inline container `option_map` on grammar-validated maps (sweep: clean) | clean | Inline container `option_map` reads grammar-validated task options |
| R1-F6.17 | `preflight/inputs.rs` `with:` read after `with_mapping_shape` admission (sweep: clean) | clean | Reads `with:` after `with_mapping_shape` admission |
| R1-F6.18 | `child_inputs.rs` composed frontmatter object (not a declaration; clean) | clean | Reads the composed effective frontmatter object, not an authored declaration |
| R1-F6.19 | `prepare.rs` `prompt` setter shape checked by CLI `--set` admission (clean) | clean | Reads a setter's `prompt`, shape-checked by CLI `--set` admission |
| R1-F6.20 | `prepare.rs` diagnostic occurrence detail (not a declaration; clean) | clean | Diagnostic occurrence detail, not a declaration |
| R1-F6.21 | Found late: location of a refused `prep` target's declaration error | clean | Refused `prep` target renders at the caller's `prep` directive with the inner typed code; this is the existing placement for every prep-target failure (spec: a rejected call keeps its existing code, typed details and diagnostic location) |

> **inventory complete:** 124 rows

### Outcome

**Complete.** Elapsed 4 h 49 min (2026-12-08T23:30:13-08:00 → 2026-12-09T04:19:15-08:00).

Parent findings: 6 total = 6 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Ledger rows: 136 (78 fixed, 58 clean), none open. No finding or child row remains open.

Final verification:

| Check | Result |
| --- | --- |
| Claudine `just test` (Linux, after the last production change) | 17508 passed, 16 skipped; none at or above 5 s |
| Claudine `just lint` | clean |
| Darkmatter `just test` (Linux) | 20195 passed, 10 skipped; none at or above 5 s. The first run stopped on `darkmatter-lsp` `stdio_subprocess::malformed_settings_json_is_rejected_by_the_transport` (broken pipe in the stdio harness); it passed alone and in the full rerun, so it is recorded as load-sensitive; this repair does not touch DMLS |
| Darkmatter `just lint` | clean |
| `just check-tier-coverage claudine` / `darkmatter` | 0 stranded each |
| Cross-OS (`just cross-check`, required: path resolution and path-bearing diagnostics changed) | macOS: `claudine` 8191/8191, `claudine-cli` 8995/8995 on rerun after R1-F1.20 (first run 5 failed), `darkmatter` 14372/14372. Windows: `claudine` 8092/8092, `claudine-cli` 7699/7699, `darkmatter` 14304/14304. WSL: `claudine` 8191/8191, `claudine-cli` 8996/8996, `darkmatter` 14371/14371. Windows and WSL ran before the R1-F1.20 fix and the `sequence_supplier_origin` split; the fix is a spelling-independent comparison, verified on Linux and macOS |

Slow tests (two attempts, then reported):

- New tests on Windows: `root_runtime_writes` 2.4–10.3 s in the package run and 5.25 s alone for `a_preflight_report_names_an_inherited_root_write_as_the_write`; `sequence_supplier_origin` 3.6–5.5 s. Attempt 1 measured each module alone on an idle rig. Attempt 2 split each `sequence_supplier_origin` case into a dry-run and a run test (11 → 19 tests, every assertion kept). Afterwards: `sequence_supplier_origin` 1.33–2.58 s, `root_runtime_writes` 1.16–4.71 s (8.8 s module), the single test alone 3.74 s. None at or above 5 s on an idle Windows rig. Remaining cost: about 1.7 s of idle time per `claudine` spawn from the test binary on Windows, and the passive advisory pass preparing all four Claudine YAML kinds from text (needs a Darkmatter kind-index API change).
- Contended package runs, Windows and WSL legs running at the same time: Windows `claudine-cli` 684 of 7699, WSL `claudine-cli` 939 of 8996, WSL `claudine` 18 of 8191, Windows `darkmatter` 5 of 14304, WSL `darkmatter` 1 of 14371 at or above 5 s. These are recorded per test in each rig's `~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`. They span modules this repair did not touch and match the overlapping-rig contention the review already reports; the attempts above show the new tests drop under 5 s once the rig is idle. Linux and macOS have none.
