---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Completion analysis prunes schema alternatives that start can still select
    result: fixed
  - id: R1-F2
    priority: high
    description: Sequence proof ignores shell writers that run before a prompt is read
    result: fixed
  - id: R1-F3
    priority: high
    description: Inherited key presence overrides the winning document placeholder origin
    result: fixed
  - id: R1-F4
    priority: high
    description: Required-property reports lose authored declaration locations
    result: fixed
  - id: R1-F5
    priority: high
    description: The sequence-wide barrier excludes nested bodies and root references
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-14T01:50:30-08:00
spec: 2026-12-05-compose-prompts-only-for-eager-required/spec.md
implemented: true
description: A **fix** review of `2026-12-05-compose-prompts-only-for-eager-required/spec.md`
fix: 2026-12-05-compose-prompts-only-for-eager-required/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-14T02:12:03-08:00"
next: 2026-12-05-compose-prompts-only-for-eager-required/review-2.md
---

# Review 1

The fix is **not production ready**. Five findings remain. All have a repair within the spec; none needs a human ruling. This is the first review, so there are no previous findings to close or carry forward.

The shared launch projection, fake-provider completion checks, eager-input collection, passive validation view, registered error detail, and prompt migrations work in the tested control cases. The remaining problems are in deciding what can still change before completion, preserving the source of a placeholder, locating declarations, and applying the sequence-wide barrier to every supported form.

## Scope and method

Read the [spec](./spec.md), [plan](./plan.md), and [implementation log](./implementation-log.md), including its 34 `decisions-for-review` entries. Two independent readers examined decisions and deferred work in parallel, as requested. The spec has no general exception authorizing departures from its contract. Its settled container and validation-view rulings supply the defaults for those subjects.

Reviewed the fix's changes from `b51a39df0` through the current tree, including the pre-existing uncommitted Phase 6 edits. Other lifecycle-call-form work in that range was distinguished from this fix. Traced the analysis through direct admission, sequence preparation and admission, dry-run reporting, `md schema validate`, and DMLS. Consulted the Claudine, Rust, Rust testing, and Just skills and the test toolkit documentation.

Reproductions used the existing hermetic fixtures: local temporary documents, the compiled fake Goose provider, public in-process APIs, and unpresented LSP sessions. Temporary review probes were appended to already declared test modules, run with `just test-slice`, and removed. No production code, retained tests, spec text, or spec frontmatter was changed by this review. The only retained edits are this review and the implementation-record correction below.

## Findings

### R1-F1 — Completion analysis prunes schema alternatives that start can still select

**Priority: high. Authority: spec**, “A diagnostic about a property in a union must be supported by every still-viable alternative” and “When a branch, value, or target is unresolved, carry that uncertainty forward.” The spec also requires following writes in action order. A literal value at launch is insufficient proof that its schema alternative will still apply after `start` changes that value.

**Defect class:** schema alternatives are discarded using an initial discriminant without accounting for reachable writes to that discriminant.

In Darkmatter, [the completion analysis](darkmatter/lib/src/lifecycle/prompt_completion.rs) builds its unsettled-key set from pending values and placeholders, then [selects completion alternatives](darkmatter/lib/src/markdown/schemas/prompt_arms.rs). Lifecycle writes are considered only after that selection. Once an alternative is discarded, changing its discriminant during the lifecycle cannot restore it.

This ordinary prompt is refused with `output/required-property`, naming `revision`, before its provider starts:

```yaml
agent: goose
$schema:
  - mode: literal(a)
    revision: string(required)
  - mode: literal(b)
    note: string
mode: a
start:
  - set: {mode: b}
```

Give it a nonempty body and run `claudine compose ./doc.md`. At completion, alternative `b` accepts the document without `revision`. As a control, adding `failure: [{retry: 1}]` makes the early finding advisory: the same `start` executes, exactly one fake-provider launch occurs, and completion succeeds. The retry is never needed. This proves that the original early refusal removes a successful path.

The bounded sweep followed the selected alternatives into the public analysis result, live refusal, sequence barrier, and passive reports. For the shared mutation probes, `kind` was the discriminant and `ticket` the required field; that is the same shape as the example above.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Darkmatter public completion analysis | Literal `a`, `start` sets discriminant to `b` | `ticket/missing/certain`, error | Retain the alternative that the write can select; no certain refusal |
| R1-F1.2 | Same analysis, frontmatter mutation | Known active-document `set_frontmatter(doc.md, kind, b)` | Same certain error | The self-write keeps alternative `b` possible |
| R1-F1.3 | Same analysis, merge mutation | Known active-document `merge_frontmatter` with `{{ { kind: 'b' } }}` | Same certain error | The merge keeps alternative `b` possible |
| R1-F1.4 | Claudine direct live admission | Example above | Failure, zero launches | Launch and pass completion |
| R1-F1.5 | Claudine direct dry run | Same document | Error, exit 2 | No certain missing-property error |
| R1-F1.6 | Claudine sequence-wide barrier | One named prompt task targeting that document | Failure, zero launches | Admit the valid task |
| R1-F1.7 | `md schema validate` | Same shape, recognized prompt | Spurious possible-missing warning | No finding claiming the obsolete alternative's requirement |
| R1-F1.8 | DMLS published diagnostics | Same recognized prompt | Same spurious warning | Same correction as the shared analysis |
| R1-F1.9 | Shared analysis control | Pending discriminant, supplied through `with_pending` | Clean: alternative without the requirement remains viable | Clean; existing union regression passes |
| R1-F1.10 | Shared analysis control | Fixed literal discriminant, no writer | Correct certain-missing finding | Refuse the actually impossible completion |
| R1-F1.11 | Live completion control | Example plus available failure retry | One launch, successful completion | Success confirms alternative `b` is valid |

**Recommended repair:** before selecting alternatives, summarize reachable writes that overlap discriminant keys. Keep those keys unsettled when a write may change them, including uncertain targets and keys. Reuse the existing write walk and bounded joins; do not evaluate expressions or read files to strengthen proof. Add shared tests for the three writer forms above and representative live/dry-run wiring. Conservative uncertainty is sufficient; exact alternative switching is not required.

### R1-F2 — Sequence proof ignores shell writers that run before a prompt is read

**Priority: high. Authority: spec**, “Refuse there only if a prompt will run and the available facts prove its failure even after allowing for earlier steps and enclosing hooks,” and “Honor a route's actual read order.” The plan states the same boundary as “no possible earlier writer.” An earlier shell command has undeclared effects; that does not establish that it writes nothing.

**Defect class:** an unknown write effect is represented as an empty write set, allowing an unsound certain-failure decision.

Claudine's [sequence completion walk](claudine/lib/src/composition/sequence/preflight/completion.rs) handles a shell task with `PreflightAction::Shell { .. } => {}`. Its summaries of enclosing event writes also collect named frontmatter writes without carrying shell uncertainty. The later prompt remains decisive even though its file is read after the command runs.

Reproduction on Linux, with the harmless local command approved through the fixture's shell permissions:

```yaml
kind: sequence
agent: goose
sequence:
  - name: publish
    shell: "sed -i '/^agent: goose/a revision: ready' doc.md"
  - name: read
    prompt: ./doc.md
```

`doc.md` declares `revision: string(required)`, has `agent: goose`, and has a nonempty body. The command inserts `revision: ready` into its frontmatter. The current run refuses before executing the command. Add only `when: "true"` to the reader task and the barrier leaves admission to its turn: the command runs, the prompt launches once, and completion passes. No shell-text inspection is needed to handle this safely.

The sweep covered both task effects and the hook summaries consumed by the barrier, including their serial and nested propagation.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Root serial task walk | Shell writer before the reader | Early required-property refusal; writer never runs | Unknown effects prevent a certain refusal; recheck at the reader's turn |
| R1-F2.2 | Nested sequence task walk | Same two tasks in a referenced nested sequence | Same false early refusal | Same read-order behavior |
| R1-F2.3 | Serial group task walk | Same tasks in a group with `max_parallel: 1` | Same false early refusal | Earlier serial effects remain uncertain |
| R1-F2.4 | Container entry-event summary | Same writer in root `start`, then reader task | Same false early refusal | The child read can observe the preceding hook's disk write |
| R1-F2.5 | Per-task live admission control | Root serial example with reader guard `true` | Writer runs; one launch; completion passes | Pass after the fresh read |
| R1-F2.6 | Declared earlier frontmatter writer | Existing `required_property_sequence_earlier_task_writer_leaves_the_reader_to_its_turn` | Clean: no premature refusal | Keep this behavior |
| R1-F2.7 | Parallel in-memory publication control | Existing parallel sibling-write regression | Another leg's runtime state does not satisfy the reader | Keep leg isolation |
| R1-F2.8 | `initialize` shell site | Same command in `initialize` | Correct `lifecycle/not-allowed/shell` refusal | Clean: this route cannot execute a shell writer |
| R1-F2.9 | Legacy task setup/teardown summaries | Same writer under task `setup` or `teardown` | Correct `lifecycle/removed` refusal before execution | Clean for authored input: these legacy fields are not admitted |

**Recommended repair:** carry an unknown-effects fact for reachable shell tasks and shell actions in enclosing hooks that run before the relevant read. Propagate it in serial order and through joins without treating one parallel leg's runtime values as another's. Keep the per-task check decisive once the actual file and inputs are available. Use a native fixture executable for permanent cross-platform regressions; the Linux `sed` command above is a review reproduction, not a proposed portable test dependency.

### R1-F3 — Inherited key presence overrides the winning document placeholder origin

**Priority: high. Authority: spec**, “The classification must follow the winning value's recorded origin,” including “a document-authored expression that resolves to” null. The shared state rule also places the child's own frontmatter above inherited parent state. Merely finding a key in a lower-precedence input does not make the winning document expression caller-authored.

**Defect class:** placeholder ownership is inferred from whether any input layer contains the key, rather than from the origin of the value that won.

Darkmatter's [document-key classifier](darkmatter/lib/src/markdown/compose/schema_validation.rs) removes every key present in inherited or external state. Claudine's [document-authored-key classifier](claudine/lib/src/composition/schema/mod.rs) applies the same blanket inherited-key exclusion. The later check of retained value origins cannot restore a key already removed from that set.

Reproduction: a sequence root supplies `revision: parent-value`; its prompt has the following frontmatter and a nonempty body:

```yaml
agent: goose
$schema:
  revision: string(required)
revision: "{{ null }}"
start:
  - set: {revision: ready}
```

The child expression wins and evaluates to null. Direct `compose` succeeds, but invoking the same child through the sequence fails before launch with `parameters/invalid-type`. The rendered error explicitly says, “The value comes from the document's frontmatter,” and points at the expression. This is the exact origin the placeholder rule should recognize.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Darkmatter public composition | Document null-producing expression; inherited `owner: parent` | `SchemaValidationFailed`, null type mismatch; expression origin retained | Accept the document-authored launch placeholder |
| R1-F3.2 | Same public composition | Same expression; external state holds `owner: parent` | Same mismatch and document expression origin | Same placeholder treatment |
| R1-F3.3 | Claudine sequence compose task | Example above, inherited `revision` | `parameters/invalid-type`, zero launches | Defer the placeholder; `start` supplies it; completion passes |
| R1-F3.4 | Claudine explicit inline task | Same inherited/expression shape, `inline-compose:` task | Same type refusal | Defer the winning document placeholder in this mode too |
| R1-F3.5 | Direct compose control | Same document without inherited key | One launch and successful completion | Keep the existing placeholder behavior |
| R1-F3.6 | Public launch validator control | Authored-key set identifies the document null | Placeholder accepted | Clean: the core validator already respects its supplied ownership fact |
| R1-F3.7 | Caller-null controls | Setter, `--set`, explicit data override, and inherited-null fixtures in `prompt_launch_placeholders` | Existing type refusals pass | A null that actually wins from a caller remains a supplied invalid value |
| R1-F3.8 | Defaults and nullable controls | Applied default; `unknown(required)`; nullable union alternatives | Existing default/null-preservation tests pass | Preserve these distinct outcomes |

**Recommended repair:** determine placeholder eligibility from the recorded winning source after state folding and expression evaluation. Preserve the caller-null refusal when that caller value wins. If a null-winning source is currently unrecorded, repair that recording instead of excluding every key ever held by a parent. Exercise both public composition and Claudine admission so fixing one classifier does not leave the other rejecting the value.

### R1-F4 — Required-property reports lose authored declaration locations

**Priority: high. Authority: spec**, “Point to the authored declaration using the existing location conventions” and “Exercise each report surface with representative findings and source positions.” File-only live reports were left as an implementation decision, but the spec does not exempt them. The same omission also affects referenced and union declarations on passive surfaces.

**Defect class:** report projections discard or cannot address declaration positions even when the authored source is available.

Claudine's [live admission reporter](claudine/cli/src/commands/wrap/harness_orch/loop_control.rs) constructs file-only warning locations; its [required-property error projection](claudine/lib/src/composition/error/user_events.rs) also falls back to the prompt file. The [dry-run locator](claudine/cli/src/commands/document_check/inputs.rs) assumes an object `$schema/property` path. Darkmatter's [prompt-validation locator](darkmatter/lib/src/markdown/schemas/prompt_validation.rs) uses the same object-only lookup and provides no referenced declaration location to [the `md` reporter](darkmatter/cli/src/commands/schema/validate.rs). DMLS's [declaration locator](darkmatter/dmls/src/diagnostics/required_property.rs) falls back to the entire `$schema` value for a root union.

For a single inline object declaration on line 4, direct live `compose` reports only `doc.md`; it has no line or declaration excerpt. Its dry run correctly reports the declaration and excerpt. For a recognized prompt using `$schema: ./schema.yaml`, `md schema validate --output json` returns only the prompt filename and an empty `related` list. The linked schema declaration is therefore unreachable from that record.

The union reproduction used this declaration, with `mode: a` in the document and no writer:

```yaml
$schema:
  - mode: literal(a)
    ticket: string(required)
  - mode: literal(b)
    note: string
```

With `agent` and the Markdown opening fence preceding this block, `ticket` is on line 5. The `md` record has no line; DMLS highlights the schema collection starting on line 4 rather than the `ticket` declaration.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Live compose refusal | Local object declaration | Filename only; no declaration excerpt | Authored declaration location |
| R1-F4.2 | Live warning projection | Conditional writer, local declaration | File-only location by the shared emitter's explicit construction | Locate the same declaration as the refusal |
| R1-F4.3 | Sequence/proxy/prep live reporting | Required-property refusal through shared live/error projection | Same file-only projection; prep's error code still routes correctly | Preserve declaration location through the wrapper |
| R1-F4.4 | Compose dry-run object control | Existing local `revision` declaration | Correct declaration line and marked excerpt | Clean |
| R1-F4.5 | Compose dry-run reference control | Existing linked schema fixture | Correct `$schema` call site and related declaration | Clean |
| R1-F4.6 | Compose dry-run root union | Selected alternative declares `revision` | Filename only; no marked declaration | Locate the selected supporting declaration |
| R1-F4.7 | `md` local object control | Existing `ticket` declaration | Correct line 6 | Clean |
| R1-F4.8 | `md` referenced schema | `schema.yaml` declares `ticket` on line 2 | Prompt filename only; `related: []` | Located reference and related authored declaration |
| R1-F4.9 | `md` root union | `ticket` on line 5 | No line | Declaration on line 5 |
| R1-F4.10 | DMLS object/reference controls | Existing published-diagnostic tests | Exact property range or exact reference plus related declaration | Clean |
| R1-F4.11 | DMLS root union | Same `ticket` declaration | Range starts on line 4 and spans the schema collection | Property declaration on line 5 |

**Recommended repair:** retain and reuse schema declaration source maps at the common finding/report boundary, including alternative indices. Carry those locations into live errors and warnings; reuse the existing reference-plus-related-location convention across passive reports. Use a file-only fallback only when the declaration truly cannot be located. A new reporting format is unnecessary. Add local-object, root-union, and referenced-schema controls for the adapters that currently lose locations.

### R1-F5 — The sequence-wide barrier excludes nested bodies and root references

**Priority: high. Authority: spec**, “Keep the sequence-wide check before the first task,” explicitly covering “sequence steps that send the root body,” and “An inline `sequence: [ … ]` and the same list in a referenced file are interchangeable.” The implementation deliberately leaves whole supported classes to per-task admission, even when their failure is already provable without running anything.

**Defect class:** supported prompt occurrences are unconditionally omitted from the whole-sequence proof rather than analyzed with their lexical scope and lifecycle facts.

Claudine's [completion occurrence walk](claudine/lib/src/composition/sequence/preflight/completion.rs) attaches body findings only when `root` is true. Its [checked-sequence preparation](claudine/lib/src/composition/sequence/preflight/check.rs) also sets the entire graph's `clean` fact false whenever an input owner is a root reference. Both choices disable the pre-first-task refusal for cases the spec includes.

Reproduction for a selected nested body:

```yaml
kind: sequence
agent: goose
sequence:
  - name: first
    prompt: ./plain.md
  - name: nested
    sequence: './child.md -> rows'
```

`child.md` has `$schema: {revision: 'string(required)'}`, `rows: [{name: inner}]`, and a nonempty body. It has no writer, guard, handoff, or recovery. `plain.md` is the existing plain-prompt fixture: `Plain.` with no lifecycle or declared writes. The run launches its fake provider once, then refuses the nested body with `output/required-property`. A root sequence referencing a YAML file containing that plain prompt followed by an explicit missing-property prompt behaves the same way. Moving those YAML rows inline refuses before any provider launch, verified with an otherwise identical control.

The control matches the existing later-task-refusal regression's assumptions about an earlier plain prompt. The wrong outcome is an unnecessary provider invocation before a completion failure the equivalent inline form already refuses. An earlier draft used an append recorder; that also ran, but declared disk writers deliberately widen the current proof, so the final reproduction uses the plain-provider control to isolate the unconditional occurrence exclusions.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Nested selected body occurrence | Plain prompt, then `child.md -> rows` | One provider launch; body refused at its turn | Zero launches; refuse before the first task |
| R1-F5.2 | Root referenced sequence owner | `sequence: ./rows.yaml`; plain prompt then explicit prompt | One provider launch; child `blocked`/`finalize` run at its turn | Zero launches; same initial barrier as inline rows, with root refusal routing |
| R1-F5.3 | Other nested body placements | Nested body under the recursive walk | Code invariant: body findings are attached only for `root == true` | Include nested occurrences with their own document and masked hooks |
| R1-F5.4 | Other whole-document root references | Root-reference input-owner classification | Code invariant: any root-reference owner forces `clean = false` | Model that owner's entry events rather than disabling the entire proof |
| R1-F5.5 | Inline explicit-prompt control | Same plain prompt followed by the same explicit missing-property prompt, with rows inline | Refused before any provider launch | Keep the existing barrier |
| R1-F5.6 | Root body control | Existing masked-root-body regression | Refused before launch | Keep masking container hooks for the provider body |
| R1-F5.7 | Guard/recovery controls | Existing skipped-task and enclosing-handoff regressions | No premature refusal | Keep uncertainty only where a real guard or control path supplies it |

**Recommended repair:** attach completion facts to nested body occurrences using their source, effective mode, inherited inputs, and masked provider hooks. For root references, model the referenced owner's lifecycle and scope instead of marking every occurrence nondecisive. Reuse the loaded graph where possible. Put the plain fake-provider prompt before each certain failure and assert zero launches and refusal through the root's existing blocked route. This work belongs to this fix and does not require another spec.

## Implementation decisions (informational)

The record readers found no mandatory author ruling. The following records every independent choice, as well as the spec-directed choices the implementer explicitly flagged. None belongs in `human-review-items`: the compliant choices are recommendations to keep, the internal choices are reversible, and the defects have spec-aligned repairs above.

- Project the shipped Darkmatter baseline along with the other SimplifiedSchema layers. The spec already requires this; lifecycle parsing continues to judge action syntax.
- Use inherited/external key presence to compensate for missing null supplier records. Replace this shortcut as R1-F3 recommends; it is not a decision the author must make.
- Apply the launch projection during coercion, with the existing unphased fallback if projection cannot be built. Keep phase-consistent coercion and the ordinary preparation error path.
- Judge Markdown containers with the unphased container contract. This follows the settled container ruling.
- Give provider body steps prompt timing. The early log's launch-then-completion-failure description was superseded by the later admission implementation; it is historical phase progress, not an additional final-state decision.
- Rewrite the three shared renderer-corpus cases locally to eager inputs for Claudine's tests. Keep this bounded fixture choice; it avoids altering Darkmatter's unrelated golden inputs.
- Permit non-simple-object roots when merging a layer's own projection. Keep the tested pattern-key behavior. The final projection revision is 5; the later adjustment did not change previously accepted projection results.
- Choose the required-property remedy wording, implement typed-detail projection earlier in the plan, and omit the generic certainty boolean through an internal typed parameter. Keep these implementation details.
- Retain the additional unphased and launch schema judgments rather than change union-related unknown-key diagnostics as a performance shortcut. The record's estimated savings do not establish an equally safe, equally small repair. The remaining optimization is informational.
- Grade absent properties as `possible` in passive views without invocation inputs. Keep this: an editor cannot prove what a caller will supply.
- Treat reachable, available recovery as uncertainty without proving that another attempt supplies the value. Keep the conservative result; the final completion check still enforces the contract.
- Count additional ending controls, including retry/resume/defer, as possible exits before this completion check. Keep uncertainty where the route can leave.
- Avoid a second completion finding for a supplied value already rejected at launch. Keep the single authoritative launch report.
- Model dotted lifecycle `set` paths using Claudine's nested runtime semantics. Keep the analyzed consumer's behavior; ordinary `md` composition is not silently opted into this prompt analysis.
- Prune union alternatives despite later discriminant writes. Repair under R1-F1.
- Use the effective declaration-origin map instead of introducing a per-arm accessor. Keep valid origin information; repair missing alternative/source locations under R1-F4 without inventing a new public format.
- Recognize prompt modes through existing selected-host metadata and fixed Claudine bundle paths. Keep this plan-directed choice; no manifest/profile format change is needed.
- Leave literal frontmatter-mutation targets unresolved when the admission caller has no admitted target identity. Keep conservative warnings rather than run extra resolution solely to prove failure. More precise target facts remain a reversible optimization.
- Interpret remaining retry/resume/proxy budgets generously. Keep the safe over-approximation; spent or unavailable transitions still supply no recovery.
- Emit live file-only required-property locations. Repair under R1-F4; this is not an accepted exception to the diagnostic contract.
- Add the internal legacy diagnostic code alongside the registered public event. Keep the distinct typed projection; reusing the older completion-error detail would misdescribe the event.
- Perform a second checked sequence walk for the live barrier. Reusing the loaded graph remains preferable during the barrier repairs; there is no human decision about this internal structure.
- Restrict the barrier around guards, loops, unresolved targets, and enclosing control paths. Keep justified uncertainty; repair ignored shell effects under R1-F2 and unconditionally excluded body/reference forms under R1-F5.
- Change the selected-nested-body regression from completion failure to per-task refusal, then change its dry-run expectation to exit 2. Keep the per-task behavior, but add the missing zero-earlier-launch assertion required by R1-F5.
- Add the `composed_setter` reason and reject assignment plus `--composed` for a recognized prompt before validating the batch, with exit 2. Keep the spec-aligned finished-artifact view and its typed usage error.
- Let `md schema validate` omit referenced declaration positions while other passive surfaces retain them. Repair under R1-F4.
- Replace recognized-prompt DMLS validation with the complete passive launch view, including document placeholders and advisory eager absence. Keep the host-scoped behavior; the ordinary-document controls pass.
- Treat non-looping `initialize` memory-only setters according to the runtime's actual event-local lifetime. Keep the tested live/dry-run agreement; persisted writes and looping state have different observation timing.
- Report earlier-written, not-yet-known values as “not checked” in the dry run and suppress duplicate pending-input rows. Keep this existing preview convention; per-task admission judges actual values later.
- Use a three-state internal completion-check selector so dry runs reuse their prepared schemas. Keep this reversible structure and its preparation-count invariant.
- Treat authored text-bearing templates and whole-value shell substitutions as present before launch validation, while whole-value expressions can still yield a null placeholder. Keep the rendered-value validation boundary and pending-input controls.
- Admit complete user-event warning records alongside older warning records in JSON schema-validation output. Keep the typed detail/location-preserving representation and its conformance test.
- Use built-in append recorders for the frozen PR staging fixture and end the fake commit with skip. Keep this portable test seam. Shell-approval behavior and the full live PR handoff are separate existing tests; the frozen fixture still proves commit, abort, and unattended refusal.
- Summarize and link canonical docs in caller skills rather than restructure the documentation for transclusion. Keep the small summaries; this is reversible documentation layout.
- Make the unused `unstaged` declaration optional and reconcile the finalization prompt's description. Retain its existing routing in this fix. The suspicious `untracked` expression was not promoted to a finding from speculation: a frozen untracked-spec control did reach its commit stub.
- Correct pre-existing opt-in PR rehearsal field names and wrapped-text assertions while migrating prompts. Keep the bounded verification maintenance.
- Retain shared recovery-driver arms found unreachable specifically for admission refusals. Keep the shared driver; their mere presence is not a reachable defect.
- Remove attempted mixed Markdown-sequence tests after the existing grammar rejected executable rows in a state-only Markdown list. Keep the grammar's existing test coverage; this is not deferred functionality.

Remaining deferred work is limited to more precise recovery/target dataflow, avoiding duplicate schema judgments or graph reads, faster sequence default-plan compilation, and optional documentation restructuring. The missing behavior identified in R1-F1 through R1-F5 is repair work, not accepted deferral. Publication, final gates, and cross-OS checks that earlier phases postponed were subsequently recorded as completed. None of these choices requires interrupting the author.

## Verification and coverage

The retained tests run through declared targets and the L1 filter. The new Claudine fixture-dependent modules are enabled by the canonical `test-fixtures` feature. Both `just check-tier-coverage claudine` and `just check-tier-coverage darkmatter` completed with zero stranded tests.

| User-facing requirement | Strongest relevant verification reviewed/run | Outcome |
| --- | --- | --- |
| Only required eager inputs are collected at launch in both modes | L1 public preparation tests and both eager-only PTY collection tests | Pass |
| Defaults, generated values, nested requirements, raw JSON Schema, baseline and trigger timing | L1 public launch/phase tests | Pass for existing controls |
| Document placeholders versus supplied null | L1 public composition and fake-provider session tests | Controls pass; inherited winning-expression gap is R1-F3 |
| `start` supplies completion state while the earlier body renders its fallback | L1 real CLI session with compiled fake provider | Pass |
| Certain refusal before launch and blocked error detail; failed completion through failure | L1 real CLI sessions with recorded event/action/launch files | Pass for controls; proof and barrier gaps are R1-F1, R1-F2, R1-F5 |
| Recovery, skip, proxy/prep targets, and inline accepted edits | L1 fake-provider sessions | Pass for existing routing controls |
| Inline exact-token advisory suppression | L1 shared analysis, CLI, and published DMLS diagnostics | Pass |
| Sequence guards, earlier publication, root-body masking, parallel state isolation, container parity | L1 public graph/preparation and CLI fixtures | Controls pass; missing placements/order are findings above |
| Dry-run grading, one deferred-presence report, and declaration locations | L1 CLI JSON/stderr reports | Grades/duplicate suppression pass; R1-F1 and R1-F4 remain |
| Default recognized-prompt schema validation and `--composed` | L1 real `md` CLI, including output-contract validation | Pass for view selection and controls; R1-F4 covers locations |
| DMLS host selection, registered code/detail completion and validation | L1 unpresented LSP sessions with published diagnostics/completions | Controls pass; R1-F1 and R1-F4 remain |
| Shipped PR prompt commit/abort/unattended behavior | L1 frozen local prompt fixture with ordered action recorders | All three pass |

L1 is the appropriate level for these data, lifecycle, and report contracts. The spec introduces no terminal-emulator rendering requirement or OS-keyboard encoding requirement needing L2/L3. The PTY tests verify input collection, not a new physical-key protocol. No terminal or browser window gained focus.

Commands and results on Linux:

- Claudine: `just test-slice 'test(/^required_property/) | test(/^prompt_launch_contract/)'` — 42 passed, none at or above 5 seconds.
- Darkmatter: `just test-slice 'test(/^prompt_launch/) | test(/^prompt_completion/) | test(/required_property/)'` — 93 passed, none at or above 5 seconds.
- Claudine: expanded slice adding `pr_dirty_frozen` and the two eager-only PTY tests — 47 passed, **one slow test at 5.011 seconds**, named below.
- That slow test alone, selected by its exact name — passed in 4.178 seconds.
- Temporary public-API/CLI/LSP probes reproduced every affected row described above. Their assertions of the spec-required behavior failed for the reported defects; positive controls passed. Early probe drafts using retired task hooks, an illegal initialize shell, or the wrong inline task spelling were corrected or excluded as invalid inputs, not reported as defects.
- A supplied root-union `number` value of `many` was rejected before launch as expected. Numeric-to-string conversion was not treated as a type-validation defect.
- Both tier-coverage audits passed. `git diff --check` passed. The worktree's `md get` reader parsed the saved review's frontmatter and confirmed five findings, `ready: false`, no human items, and `implemented: false`.

The implementation record contains full area and cross-OS runs. This review used focused local checks of the changed contract and its real entry points; it does not present those historical runs as newly executed evidence. Cross-OS evidence is not a readiness finding here.

### Input robustness matrix applicability

This fix changes phase projection, semantic validation, analysis, and report serialization over existing parsed values. It introduces no file/configuration loader, deserializer, or format grammar. The configuration-reader matrix therefore does not apply. The output warning-record union is a writer contract, covered by its conformance test.

Inspected the changed paths for defaulted fields, `Option` presence conflation, string filtering, `unwrap_or_default`, and discarded parse errors. Lifecycle parse fallbacks on passive surfaces were traced to their separate validation diagnostics; they are not a new configuration-loader acceptance rule. Placeholder null ownership was tested separately and is R1-F3, not an absent-versus-null parser finding.

### Reported slow tests

The implementation's latest Linux area-run report records 481 slow Claudine CLI tests, five Claudine library tests, and seven DMLS tests. These are not claimed to be under budget. Its two investigations of the shared sequence dry-run cost are already recorded; no third optimization attempt or full-suite rerun was made in this review.

The following consolidates the named final samples and the newly observed review sample. “Not recorded” identifies a gap in the historical record, not another finding.

| Test / group | OS | Before / earlier measurements | After / latest reported measurements | Attempts or explanation |
| --- | --- | --- | --- | --- |
| `required_property_dry_run::required_property_dry_run_task_initialize_set_matches_the_live_refusal` | Linux | First review slice 4.748 s | Expanded slice 5.011 s; alone 4.178 s | Remeasured alone after the threshold crossing; no code change. Shared sequence dry-run cost was already investigated in the implementation. These are slices, not a new full package run. |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Linux | Phase 5 alone 8.3 s; package 10.2 s | Alone 8.5 s; new full-package after-time not separately recorded | Shared investigation: sampled default-plan compilation; rejected skipping plans because defaults exist. Second investigation ruled out an apparent duplicate compilation because the launch projection is a distinct schema. No source change. |
| `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success` | Linux | Earlier alone measurement not recorded; Phase 5 package 9.7 s | Alone 7.2 s; new full-package after-time not separately recorded | Same two shared investigations; not a fresh speed claim |
| `dry_run_body_mode::selected_nested_body_defers_ordinary_inputs` | Linux | Alone 5.06 s; package 5.67 s in Phase 3 | Later exact pair not recorded in the named sample | Recorded attempt measured the shared dry-run cause; the live refusal made the live half cheaper |
| `dry_run_body_mode::empty_leg_name_cannot_register` | Linux | Alone 4.87 s; package 6.1 s | Alone 4.67 s; module 5.28 s | Phase 1 passive-derivation optimization; module time is not a full-package after-time |
| `shared_type_validation_baseline::shipped_routes::standalone_task` | Linux | Package 7.5 s | Alone and later package pair not individually recorded | Included in the shared dry-run investigation |
| Remaining Claudine CLI and library slow tests | Linux | Historical counts and group samples in the implementation log | Final report: 479 other CLI tests plus five library tests | The record does not enumerate every name or before/after pair. It groups the CLI cases by dry-run modules and points to the generated timing ledger; no individual figures are invented here. |
| `registered_error_codes::container_events::reads::task_file` | Linux | Pre-existing slow session-startup case | Alone 4.5 s; package 5.7–5.8 s | Recorded as contention-sensitive; no individual optimization |
| `claudine_task_guards::task_guards_leave_data_when_untyped` | Linux | Pre-existing slow session-startup case | Alone 4.1 s; package 5.1–5.7 s | Same |
| `claudine_task_guards::task_guards_check_pid_arguments` | Linux | Split predecessor: alone 4.6 s, package 5.5 s | Split tests initially 3.6–3.8 s alone; final group alone 4.0–4.3 s, package 5.1–5.5 s | Split preserved assertions; exact final per-test pair not separated |
| `claudine_task_guards::task_guards_inline_sequence` | Linux | Pre-existing session-startup group | Alone 4.0–4.3 s; package 5.1–5.5 s | Group range reported, not an individual before/after pair |
| `claudine_task_guards::task_guards_nested_lifecycle` | Linux | Same group | Alone 4.0–4.3 s; package 5.1–5.5 s | Same |
| `claudine_task_guards::task_guards_root_flow` | Linux | Same group | Alone 4.0–4.3 s; package 5.1–5.5 s | Same |
| `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | Linux | Same session-startup group | Alone 4.0–4.3 s; package 5.1–5.5 s | Same |
| Cross-OS slow groups | Windows / WSL2 / macOS | See implementation cross-OS table | Claudine CLI: 2,342 / 2,150 / 120 slow; other packages also have reported slow cases | No additional per-OS attempt; historical evidence only, not a readiness finding |

## Implementation record correction

Corrected the implementation log's Phase 6 blanket claim that every Definition of Done bullet was implemented and covered. A dated note, **2026-12-14**, records what the direct API, CLI, and DMLS reproductions established instead. The historical passing counts remain unchanged. This record correction is not a sixth finding or a human-review item. The spec was not edited.

## Repair

> **started at:** 2026-12-14T02:12:03-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Completion analysis prunes schema alternatives that start can still select. **Class:** union alternatives are pruned once from the discriminant's launch value, before reachable lifecycle writes that may change it are considered. Scan: `rg -n "prompt_arms\|select.*arm\|viable\|unsettled"` (122 hits, 24 files); `completion_arms(` has 1 caller (`Analysis::prepare`), which feeds 5 production consumers | fixed | Every child row is fixed or clean; slices: darkmatter `test(/^prompt_completion/) \\| test(/^prompt_launch/)` 61/61, claudine `test(/^required_property_runtime::/)` 15/15, `test(/required_property_tests::/)` 11/11, plus md and DMLS required-property slices pass |
| R1-F1.1 | Shared analysis: literal `a`, `start` `set` changes the discriminant to `b`; keep alternative `b`, no certain refusal | fixed | `Analysis::prepare` now pre-walks `initialize` (passive) / `start` (run) with `writes()` and unsettles every written key (all keys for an unknown key) before `completion_arms`. `prompt_completion::prompt_completion_a_reachable_discriminant_write_keeps_every_arm` case `set`: no findings. Pass |
| R1-F1.2 | Shared analysis: active-document `set_frontmatter(doc.md, kind, b)` keeps `b` possible | fixed | Same test, case `set_frontmatter` with `TargetFact::ActiveDocument`: no findings. Pass |
| R1-F1.3 | Shared analysis: active-document `merge_frontmatter` `{ kind: 'b' }` keeps `b` possible | fixed | Same test, case literal `merge_frontmatter`; extra cases for an unknown-key write, a guarded writer, and a passive `initialize` write are also clean. Pass |
| R1-F1.4 | Claudine direct live admission (`Admission::check`): launch and pass completion | fixed | `required_property_runtime::required_property_of_an_arm_start_moves_away_from_launches_and_passes_completion`: one fake-goose launch, `doc success`, `doc finalize`. Pass |
| R1-F1.5 | Claudine direct dry run (`previewed_completion`): no certain missing-property error | fixed | `required_property_dry_run::required_property_dry_run_arm_start_moves_away_from_is_no_error`: exit 0, no `output/required-property` row. Pass |
| R1-F1.6 | Claudine sequence-wide barrier (`OccurrenceFacts::analyze`): admit the valid task | fixed | `required_property_tests::required_property_start_write_to_a_discriminant_keeps_its_arm`: no findings, `completion_refusal()` is `None`. Pass |
| R1-F1.7 | `md schema validate` (`validate_passive_prompt`): no warning for the obsolete alternative's requirement | fixed | `required_property_schema_validate::required_property_schema_validate_keeps_an_arm_a_lifecycle_write_can_select`: no warning with the write; one warning without it. Pass |
| R1-F1.8 | DMLS published diagnostics: same correction | fixed | `claudine_schema_discovery::required_property::required_property_keeps_an_arm_a_start_write_can_select` (real Claudine registration): quiet with the write; one warning without it. Pass |
| R1-F1.9 | Control: pending discriminant via `with_pending` stays clean | clean | Existing `prompt_completion_union_findings_need_every_viable_arm` (pending discriminant, no findings) passes unchanged |
| R1-F1.10 | Control: fixed literal discriminant, no writer, stays a certain refusal | clean | Certain refusal kept for a write to another key, a write to a proven-distinct file, `with_start(false)`, and the unwritten live run (0 launches), dry run (exit 2), and sequence task; all pass |
| R1-F1.11 | Control: live run with an available failure retry, one launch, success | clean | Invariant: a reachable retry only weakens certainty (`recovery()`), and with F1.4 the same document now launches once and succeeds without the retry, which is the outcome this control proved |
| R1-F1.12 | Sibling: `prompt_launch_instance` → `declares_placeholder` arm selection (`darkmatter/lib/src/markdown/schemas/mod.rs`) | clean | `declares_placeholder` decides the launch verdict, whose discriminant is the launch value; its placeholder output's completion-time use was a separate defect, fixed as R1-F1.17 |
| R1-F1.13 | Sibling: `CompletionArms::judge_with` judges a re-admitted arm against a base that still holds the launch discriminant; must judge only the property | clean | `judge_with` keeps only problems whose `attributable_top_level_key == key`; a re-admitted arm's stale `kind` problem is on `kind` and ignored. F1.1–F1.8 show arm `b` judged Valid for the absent property |
| R1-F1.14 | Sibling: `supplied.rs` `file_reference_target` arm selection | clean | `file_reference_target` selects the `file(match)` target for a launch-supplied value only; no completion verdict reads it |
| R1-F1.15 | Sibling: DMLS `discriminated_arm` editor-shape narrowing | clean | DMLS `discriminated_arm` narrows completion/hover for the current text; it makes no completion verdict |
| R1-F1.16 | Sibling: simplified-schema validation problem narrowing (`prepared.rs`, `validate.rs`, `completion.rs`, `frontmatter_shape.rs`) | clean | Simplified-schema narrowing judges the instance actually validated (including the real completion check on final values); no later write is involved |
| R1-F1.17 | Found late: a launch placeholder `null` was counted absent in every arm, including a write-re-admitted arm whose type accepts `null` | fixed | New `Analysis::placeholder`: an arm whose completion judgment accepts `null` counts the placeholder valid. `prompt_completion_a_placeholder_is_valid_in_a_viable_arm_that_accepts_its_null` (repro clean; no-write and non-union controls stay certain) and live `required_property_placeholder_an_arm_start_moves_to_accepts_launches_and_passes_completion` (one launch, success). Both failed with the fix toggled off. Pass |
| R1-F1.18 | Found late: a union whose alternatives are not separated by a literal tag (for example `mode: string` beside `mode: literal(a)`) keeps every alternative viable, so a property only one alternative requires gets no finding | clean | Under-pruning only removes findings and never produces a false refusal; the final completion check still enforces the contract. The spec requires every still-viable alternative to support a diagnostic, and the review's R1-F1 repair states "Conservative uncertainty is sufficient; exact alternative switching is not required" |
| R1-F2 | Sequence proof ignores shell writers that run before a prompt is read. **Class:** an action whose effects are undeclared is summarized as an empty write set, so the proof treats it as writing nothing. Scan: `rg -n "PreflightAction::Shell" claudine/lib/src` (4 non-test hits); `rg -n "LifecycleActionKind::" prompt_completion.rs` (9) | fixed | Every child fixed or clean. Slices pass: `test(/required_property_tests::/)`, `test(/^required_property/)`, darkmatter `lifecycle_created_files`; `just lint` clean in claudine and darkmatter |
| R1-F2.1 | Root serial `shell:` task before the reader: no certain refusal; recheck at the reader's turn | fixed | `completion.rs` `PreflightAction::Shell` now yields `writes = None`. Lib `required_property_shell_task_before_the_reader_is_an_unknown_writer`; CLI `required_property_sequence_earlier_shell_task_leaves_the_reader_to_its_turn` (portable `claudine-fake-editor` writer runs, one launch, root success). Fails with the change reverted. Pass |
| R1-F2.2 | Same two tasks in a referenced nested sequence | fixed | `required_property_shell_task_in_a_referenced_sequence_is_an_unknown_writer`. Pass |
| R1-F2.3 | Same tasks in a serial group (`max_parallel: 1`) | fixed | Groups always parsed as `Parallel`, so legs never ran serially in the walk. A leg now inherits unknown-ness from earlier legs when `max_parallel == Some(1)` (admitted one at a time in order). In-memory keys still never cross legs. `required_property_shell_leg_before_the_reader_in_a_serial_group_is_an_unknown_writer`. Pass |
| R1-F2.4 | Shell writer in root `start`, then the reader task | fixed | Root `reach.unknown` now includes `initialize`/`start` unknown writers (`entry_unknown`). Lib `required_property_root_start_command_is_an_unknown_writer`; CLI `required_property_sequence_root_start_command_leaves_the_reader_to_its_turn`. Pass |
| R1-F2.5 | Control: reader guard `true`: writer runs, one launch, completion passes | clean | Control passes: existing `required_property_sequence_runtime_selected_refusal_follows_task_failure_routing` and the new F2.1 CLI test (writer runs, one launch, completion passes) |
| R1-F2.6 | Control: existing `required_property_sequence_earlier_task_writer_leaves_the_reader_to_its_turn` | clean | `required_property_sequence_earlier_task_writer_leaves_the_reader_to_its_turn` passes |
| R1-F2.7 | Control: parallel sibling write does not satisfy another leg | clean | Existing parallel-sibling test passes; new `required_property_parallel_shell_leg_does_not_reach_a_sibling_leg` stays certain and decisive |
| R1-F2.8 | Control: `initialize` shell refused with `lifecycle/not-allowed/shell` | clean | Root `initialize` shell is still refused by the lifecycle parser (unchanged code path) |
| R1-F2.9 | Control: legacy task `setup`/`teardown` refused with `lifecycle/removed` | clean | `setup`/`teardown` remain refused grammar; their summaries are also checked with the new predicate |
| R1-F2.10 | Sibling: shell (or `edit`) in a nested group's or sequence's entry events (`container_reach`/`entry_writes`/`all_writes`) | fixed | `container_reach` sets `unknown` from entry stacks; new `container_writes` returns `None` when any event holds an unknown writer. `required_property_container_entry_and_completion_commands_are_unknown_writers` (group `start: edit`, sequence `finalize: shell`). Pass |
| R1-F2.11 | Sibling: an earlier prompt task's own events holding `shell`, `edit`, or `prep` (Prompt arm `own` keys) | fixed | Prompt arm checks the document's events (every signal, including the loop gate) with the predicate; an unread or unparseable document counts unknown. `required_property_earlier_prompt_events_with_a_command_are_an_unknown_writer` (`success: shell`, `finalize: prep`). Pass |
| R1-F2.12 | Sibling: `Loader::note_task_writes` returns early for a `shell:` task, declaring no turn-time write | fixed | Decision: unknown writers are carried by `Reach.unknown`, which drives barrier `decisive` and dry-run grading; `turn_writes` keeps declared files only, and the per-task live check stays decisive after the real read. Rejected alternative: declaring an unresolved write over the whole mutation root, which would make every later dry-run input check `not checked`. Drifted `note_task_writes` doc corrected |
| R1-F2.13 | Sibling: `stack_writes` via `created_files` skips `Shell`/`Edit`/`prep` in hook stacks (turn-side summary) | fixed | New Darkmatter predicate `lifecycle::writes_unknown_files(nodes)` beside `created_files` (true for `shell`, whole-value `$( … )` `set`, `edit`, `prep`, `proxy`, including under `when:`), used for F2.4/F2.10/F2.11 and `side_effect`. `lifecycle_created_files` test covers it; documented in `darkmatter/docs/inline/preflight-checks.md` |
| R1-F2.14 | Sibling: root `initialize` dynamic-key frontmatter rewrites (`rewrites.unknown_keys`) are dropped in the check path | fixed | `check.rs` passes `writes_to_document(...).unknown_keys` as `CompletionFacts::root_initialize_unknown` on barrier and dry-run paths. `required_property_root_initialize_rewrite_of_unknown_keys_is_an_unknown_writer`; fails with the change reverted. Pass |
| R1-F2.15 | Sibling: body step composition `::shell` / `$( … )` effects | fixed | Decision: no existing predicate fit; added a broad scan `composes_a_command` (`$(`, `::shell`, `::file`, `prologue`, `epilogue`, since a transclusion may run a command; uncaptured text counts unknown). A false match only defers the reader to its turn. `required_property_body_step_composing_a_command_is_an_unknown_writer` and `required_property_nested_body_step_composing_a_command_is_an_unknown_writer`, with plain controls. Pass |
| R1-F2.16 | Sibling: the agent run of an earlier prompt task treated as writing nothing | clean | The review's R1-F5 controls require a plain earlier prompt (an agent run with no declared writes) to leave the barrier decisive; `required_property_sequence_later_task_refused_before_any_launch` passes unchanged |
| R1-F2.17 | Sibling: Darkmatter single-document walk maps `Shell`/`Edit` to no live write | clean | `writes()` yields writes only for `RuntimeSet`/`SideEffect`/`ExpressionFunction`; `run_shell_action` (`executor.rs:862`) and `dispatch_edit` (`:1428`) never change working frontmatter, and compose completion reads live frontmatter only |
| R1-F2.18 | Sibling: `prep` in the prompt's own stacks passes state through | clean | `run_prep` (`executor.rs:1780`) returns `()` and writes nothing back to the caller; compose does not reread within the attempt |
| R1-F2.19 | Sibling: `side_effect:` task write collection | clean | `is_side_effect_action` admits only side-effect verbs, `set`, and effect functions; `shell`/`edit` are refused. The arm now also applies the predicate |
| R1-F2.20 | Found late: `proxy` in an earlier task's events is an undeclared writer (its target runs its own events) | fixed | Included in `writes_unknown_files`; exercised by the predicate test |
| R1-F2.21 | Found late: a genuinely parallel leg's shell may finish before a sibling leg reads its file | clean | Spec: "Apply the same rule to parallel groups without attributing possible writes from one parallel leg to another"; legs are isolated as specified, and `required_property_parallel_shell_leg_does_not_reach_a_sibling_leg` pins it |
| R1-F3 | Inherited key presence overrides the winning document placeholder origin. **Class:** placeholder ownership of a null is inferred from whether any lower input layer holds the key instead of from the winning value's recorded origin. Scan: `document_keys(` 2 callers, `document_authored_keys(` 4 callers | fixed | Every child fixed or clean. Slices pass: darkmatter `prompt_launch`/`prompt_completion`; claudine `prompt_launch_contract`, `required_property`, `required_property_tests`, `composition::schema::tests`, `sequence_jit`, `child_inputs`; 7 of 11 new Claudine tests and 2 Darkmatter tests fail with the old classifiers restored; `just lint` clean |
| R1-F3.1 | Darkmatter public composition (`document_keys`): document null expression with inherited `owner` is a placeholder | fixed | `document_keys(markdown)` now decides from the recorded winner only (blanket inherited/external filter removed). `prompt_launch_placeholders::prompt_launch_compose_document_expression_over_caller_state_is_a_placeholder` (inherited `parent` and `null`); failed before the fix. Pass |
| R1-F3.2 | Same with external state holding `owner` | fixed | Same test, `--state` `parent` and `null` cases. Pass |
| R1-F3.3 | Claudine sequence compose task (`document_authored_keys` → `post_shell_validate`): defer; `start` supplies; completion passes | fixed | `required_property_sequence_compose_expression_over_inherited_state_is_a_placeholder`: no `parameters/invalid-type`, one launch, `root success`; failed before the fix. Pass |
| R1-F3.4 | Claudine explicit `inline-compose:` task: same deferral | fixed | `required_property_sequence_inline_expression_over_inherited_state_is_a_placeholder`: no `parameters/invalid-type`, one launch, no `output/required-property` (the run then ends `output/unchanged` because the fake provider edits nothing, unrelated to the placeholder). Pass |
| R1-F3.5 | Control: direct compose without inherited key, one launch, success | clean | `required_property_direct_compose_expression_placeholder_runs`: one launch, success |
| R1-F3.6 | Control: core validator honors its supplied authored set | clean | Core validator unchanged; existing `prompt_launch_literal_null_*` tests pass |
| R1-F3.7 | Control: caller nulls (setter, `--set`, data override, inherited null) keep type refusal | clean | `prompt_launch_compose_caller_null_keeps_its_type_check` still refuses all five caller nulls; its expectation now also requires a named supplier for `--state`/inherited nulls (more truthful after F3.14). Claudine `an_inherited_null_over_a_literal_null_keeps_its_type_check` passes |
| R1-F3.8 | Control: defaults, `unknown(required)`, nullable union alternatives | clean | Default, `unknown(required)`, and union tests in `prompt_launch_placeholders` pass |
| R1-F3.9 | Sibling: `authored_launch_verdict` (dry-run/document check) uses the same classifier with `options.inherited` | fixed | Shared Claudine classifier `document_owned_keys` plus `takes_inherited` in `authored_launch_verdict`; `placeholder_origin::the_authored_launch_verdict_follows_the_winning_layer` (it also had the F3.11 defect). Pass |
| R1-F3.10 | Sibling: `pre_validate_verdict` (sequence JIT) uses the same classifier | fixed | `pre_validate_verdict` uses the shared classifier; `a_document_expression_over_inherited_state_is_left_to_composition` guards it (raw `{{ … }}` was already deferred there, so no visible change for expressions) |
| R1-F3.11 | Sibling: `inherits` filter at `pre_validate_verdict` drops only `Missing` problems where inherited wins over a document literal `null` | fixed | Reproduced: `inherited_state_beneath_a_literal_null_takes_its_place` failed with a type refusal. `takes_inherited` leaves a problem whose value inherited state supplies to composition, using the precise `path/property` pointer for a missing property (the old filter dropped every missing problem whenever any inherited state existed). `sequence_child_inputs_agreement::an_inherited_value_satisfies_the_documents_required_property` still passes |
| R1-F3.12 | Sibling (opposite direction): sequence occurrence analysis treats every document key as authored even where a `with:` value wins | fixed | `completion.rs` `Occurrence.owned` excludes the call's override keys and inherited literal nulls. `required_property_document_null_is_a_placeholder_but_a_with_null_is_the_callers`; failed before the fix. Pass |
| R1-F3.13 | Sibling (opposite direction): root body analysis treats every root key as authored even where a setter wins | fixed | `root_body` excludes setter keys. `required_property_root_body_setter_null_is_the_callers`; failed before the fix. Pass |
| R1-F3.14 | Sibling: `merge_underlay` records no source for an inherited/external null over a document null | fixed | `merge_underlay` records a `null` underlay meeting a document `null` or absence as the caller's unless a nearer supplier is already recorded. Value-origin, inherited, external-state, merge-order, and setter modules: 365 tests pass |
| R1-F3.15 | Sibling: passive views (DMLS, `md schema validate`) authored sets | clean | DMLS `passive_report` and `md schema validate` have no caller or inherited layers (md excludes only `--set` keys) |
| R1-F3.16 | Sibling: `build_schema_status_report_for_mode` (no inherited state) | clean | `classify.rs` passes `inherited: None` and excludes only override keys |
| R1-F3.17 | Found late: `authored_launch_verdict` `pending_inputs` lists a missing launch-control key as pending even when inherited state supplies it | clean | `pending_inputs` only marks launch-control keys (`value_keys`, such as `agent`/`model`) "not checked" in the dry-run preview (`document_check/launch.rs:300`). It decides no placeholder ownership and no verdict, and the live run judges the inherited value. Not governed by this spec's placeholder contract |
| R1-F4 | Required-property reports lose authored declaration locations. **Class:** a required-property finding's report discards or cannot address the declaration's source position (object property, union alternative property, or referenced file). Scan: `rg -l "RequiredPropertyFinding\|CompositionError::RequiredProperty"` (11 non-test files) | fixed | Every child fixed or clean. Slices pass: darkmatter `prompt_completion`/`prompt_launch`/`user_event_required_property`, md `required_property_schema_validate`, DMLS `required_property` and `registered_error_codes`; claudine `required_property`, `required_property_tests`, `admission`, `error_renderer_corpus`, `composition::error`; located-diagnostic guards updated; docs and repo skills updated; `just lint` clean |
| R1-F4.1 | Live compose refusal, local object declaration: declaration location and excerpt | fixed | The frontmatter excerpt highlights the declaration; the occurrence is rebuilt after the excerpt places it; `RequiredProperty` counts as a document failure so `compose` prints its captured records. `required_property_runtime::required_property_refusal_is_placed_at_its_declaration`: plain key `doc.md:4`, union `:5`, reference `:3`, file list `:6`, each with the marked line. Pass |
| R1-F4.2 | Live warning projection (`loop_control.rs`), conditional writer: same declaration | fixed | `loop_control.rs` places warnings through the new `required_property_record`. `required_property_warning_is_placed_at_its_declaration` (conditional writer, `doc.md:4`). Pass |
| R1-F4.3 | Sequence/proxy/prep live reporting through the shared error projection (`user_events.rs`) | fixed | Task, proxy, and prep refusals share `admit_prompt_phase`; the barrier adds the text its walk holds. `required_property_sequence_barrier_refusal_is_placed_at_its_declaration` (`needs.md:3`). Pass |
| R1-F4.4 | Control: dry-run object declaration line and excerpt | clean | Existing dry-run object test passes |
| R1-F4.5 | Control: dry-run referenced schema call site and related declaration | clean | Existing dry-run reference test passes |
| R1-F4.6 | Dry run root union: locate the selected supporting declaration | fixed | Dry-run locator follows the finding's declaration site; `locate_held_path` locates a list item when the path ends in an index. `required_property_dry_run_union_and_reference_shapes_locate_the_declaration`. Pass |
| R1-F4.7 | Control: `md` local object line 6 | clean | Existing md object test (line 6) passes |
| R1-F4.8 | `md` referenced schema: located reference and related declaration | fixed | `LocatedRequiredProperty` gains `referenced`; md attaches the related declaration. `required_property_schema_validate_locates_referenced_and_union_declarations`: line 3 plus related `schema.yaml:2`. Pass |
| R1-F4.9 | `md` root union: declaration line 5 | fixed | Same test, root union at line 5. Pass |
| R1-F4.10 | Control: DMLS object and reference | clean | Existing DMLS object and reference tests pass |
| R1-F4.11 | DMLS root union: property declaration on line 5 | fixed | DMLS `declaration_site` reads the finding's site. `required_property_union_and_reference_shapes_locate_the_declaration`: property range, not the whole collection. Pass |
| R1-F4.12 | Sibling: the finding carries no supporting alternative index (core carrier) | fixed | `RequiredPropertyFinding` gains `alternative` and `declaration: Option<DeclarationSite>` (computed once in the analysis; `$schema` list-entry files recorded on `PhaseLayers::document_arm_files`). `prompt_completion_a_finding_carries_its_supporting_alternative_and_site` (4 shapes). Pass |
| R1-F4.13 | Sibling: `PromptAdmission::check` / `SequenceCheck::completion_refusal` carry no declaration site | fixed | Admission and the barrier carry the finding, now holding its declaration site; covered by F4.1 and F4.3 tests |
| R1-F4.14 | Sibling: terminal status block (`render/schema.rs`) shows a file link only | clean | `try_render_block_report` and `main` select the registered occurrence first, which is now located, so the status block's file-only arm is never chosen for this error |
| R1-F4.15 | Sibling: legacy `composition.required_property` JSON detail has `source_path` only | clean | The legacy detail's registered fields (`codes.rs`) are `source_path, property, problem, certainty`, with no location fields; the location belongs to the `output/required-property` occurrence, which now carries it |
| R1-F4.16 | Sibling: dry run with a union inside a referenced file, or `$schema: [./a, ./b]` | fixed | Dry-run shapes test, cases 2 (referenced root union) and 3 (`$schema` file list). Pass |
| R1-F4.17 | Sibling: DMLS `$schema: [./a.yaml, ./b.yaml]` ranges the whole collection | fixed | DMLS shapes test: file-list alternative's reference range plus related declaration. Pass |
| R1-F4.18 | Sibling: DMLS `referenced_declaration` for a referenced file whose root is a union | fixed | DMLS shapes test: referenced root union located through `union_arm(i).property(p)`. Pass |
| R1-F4.19 | Sibling: `md` referenced file whose root is a union | fixed | md test: line 3 plus related `union.yaml:5`. Pass |
| R1-F5 | The sequence-wide barrier excludes nested bodies and root references. **Class:** supported prompt occurrences are unconditionally excluded from the pre-first-task proof instead of being analyzed in their own scope. Scan: `rg -n "clean\|root\|decisive\|body" completion.rs check.rs` (181 lines; 24 exclusion sites, 6 pending) | fixed | Every child fixed or clean. Slices pass: `required_property_tests::` 40/40, `^required_property` 52/52, `check_tree_tests::` 84/84, `^dry_run_body_mode::` 131/131, `^sequence_child_inputs_agreement::` 16/16, `^dry_run_task_turn_writes::` 206/206 (three parts), `dry_run_shared_observations::` 20/20, `dry_run_schema_key_occurrences::` 199/199; `just lint` clean |
| R1-F5.1 | Nested selected body (`child.md -> rows`) after a plain prompt: zero launches; refuse before the first task | fixed | `Walk::step` analyzes nested bodies through a shared `Walk::body` (`BodyDocument`: owner source, folded call values recorded per body step by `Loader::record_body_call`, owned keys, mode from `markdown_action`/`inline_registrations`, owner events masked, container events enclosing). CLI `required_property_sequence_selected_nested_body_refused_before_any_launch`: `launches() == 0`, events `[ROOT_REFUSED]`; lib `required_property_selected_nested_body_is_decisive`. Pass |
| R1-F5.2 | Root `sequence: ./rows.yaml`, plain then explicit prompt: zero launches; root refusal routing | fixed | Root-reference `clean = false` removed. `required_property_sequence_root_reference_rows_refused_before_any_launch` and `…_root_selected_rows_refused_before_any_launch`: zero launches, root `blocked`. Pass |
| R1-F5.3 | Other nested body placements (body findings attached only when `root == true`) | fixed | Every nested Markdown body placement gets an occurrence (a nested YAML body has no document and is left to its turn). `…_nested_body_enclosing_entry_write_leaves_it_possible` (with decisive control) and `…_nested_body_enclosing_control_averts_it`. Pass |
| R1-F5.4 | Root-reference input owner forces `clean = false`: model the owner's entry events | fixed | A whole referenced root document's events and `loop:` go through `container_reach` (`ReferencedRoot`); unparseable events avert; a selection (`-> sequence`) has no document scope. `required_property_root_reference_owner_events_are_counted` (`start` write → possible, `failure: retry` → averted, none → refused, selection → refused). Decision: model those events even though the runtime does not fire them (see R1-F5.13); this can only defer a refusal to the task's turn, never refuse wrongly |
| R1-F5.5 | Control: inline explicit-prompt refusal before any launch | clean | `…_later_task_refused_before_any_launch` and new `…_inline_rows_refused_before_any_launch` pass |
| R1-F5.6 | Control: masked root body refused before launch | clean | `…_root_body_step_is_refused_with_its_hooks_masked` and lib `…_root_body_step_masks_its_own_hooks` pass |
| R1-F5.7 | Control: guard and recovery keep uncertainty | clean | Guard, handoff, writer, and shell-writer tests (lib and CLI) pass |
| R1-F5.8 | Sibling: `root_body` reads only the root's frontmatter and setters; a nested owner needs its own document, inherited inputs and mode | fixed | `root_body` and `nested_body` share `BodyDocument` and one `Walk::body`; covered by F5.1, F5.3, and F5.6 tests |
| R1-F5.9 | Sibling: `proxy`/`prep` targets get no barrier occurrence | fixed | The barrier resolves a literal, unguarded, non-`no_error` `prep`/`proxy` target at the top of root `start`, a nested sequence's `initialize`/`start`, or a prompt task's `initialize`/`start` with the live `resolve_proxy_target`, reads it through `NestedSources::captured_document`, and judges it as a prompt occurrence (`CheckedTask::handoffs`, `SequenceCheck::root_handoffs`); chains are followed with a cycle guard and `MAX_HANDOFF_CHAIN = 8`; the CLI gate also opens on `has_entry_handoff()`. The dry run reports the same findings (`Check::handoff_rows`). Tests: six lib handoff tests and four chain tests (`required_property_chained_handoff_target_is_refused_before_any_task`, guarded-link, recovery, and cycle controls); CLI `required_property_sequence_entry_prep_target_refused_before_any_launch` (0 launches; 1 with the gate disabled); dry run `required_property_dry_run_entry_prep_target_is_judged` (exit 2 at `needs.md:3`; guarded variant exit 0); `required_property_missing_in_a_prep_target_is_refused_through_the_targets_blocked` passes. A group's event `prep` is left to its turn: a group hands down live state the walk does not hold, so every key stays possibly supplied and no certain refusal is possible |
| R1-F5.10 | Sibling: any task failure anywhere sets `clean = false` | clean | A task failure is a walk refusal or an unread part, and a failed container may hide writers, so an incomplete walk proves nothing; narrowing by run order would need modeling cancellation and unread containers |
| R1-F5.11 | Sibling: the barrier runs only on the first-pass branch, not `reread_preflight_graph` | fixed | The reread branch runs for a retried root attempt; a retry from `success`, or a prompt rewritten by the earlier attempt, could leave a provable failure unchecked. The barrier now also runs there with `RootPlanRequest::layers(overrides)` carrying the earlier attempt's writes |
| R1-F5.12 | Found late: inline/referenced row parity had no regression | fixed | Lib `…_root_reference_rows_are_decisive_like_inline_rows`, `…_nested_inline_and_referenced_lists_agree`; CLI three `…_rows_refused_before_any_launch` tests. Pass |
| R1-F5.13 | Found late: `sequences.md` said a whole referenced root sequence document runs its own events and `loop:` | fixed | Verified with throwaway CLI runs and code (`wrap/sequence/mod.rs:347-352,395,580-588`, `iterate.rs:654-700`): at the root the referenced document's events and `loop:` never fire (values, `$schema`, rows apply); nested, they all run. The code is correct; the doc is corrected with a new "Events of a referenced sequence document" subsection. The barrier's conservative counting of those events only defers a refusal (R1-F5.4) |
| R1-F5.14 | Found late: `compose`/`inline-compose --dry-run` of a single document does not judge its own entry `prep` targets | clean | Live: the target's own admission refuses inside the document's `start`, before the document's provider launches, so no launch precedes the refusal. Dry run: a single-document preview never traverses `prep` targets for any input check; the spec's dry-run rule applies the analysis to the previewed prompt occurrences |

> **inventory complete:** 86 rows

### Outcome

**Complete.** Elapsed: about 5 h 25 min (2026-12-14T02:12 to 07:37 −08:00).

Parent findings: 5 total = 5 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 94 ledger rows are closed: the 86 inventoried rows and 8 `Found late:` rows. No finding or child row remains open.

Verification on Linux, after the final code change:

- `just test` in `darkmatter/`: 21,398 run, 21,398 passed, 0 failed, 5 slow (all from before this cycle). The first run failed only `section_site_guard::section_value_origins_are_read_only_through_the_accessor` (new `merge_underlay` read); its allowance was added and the guard passes.
- `just test` in `claudine/`: 18,121 run, 18,121 passed, 0 failed, 604 at or above 5.0 s, under host load of about 20. The first run stopped at `context_construction_guard::production_source_builds_contexts_only_through_the_builder` (two new `FORCE_COLOR` reads); its allowances were added and the guard passes.
- After the full runs, only tests were split (no production change). Those modules were rerun: `^required_property_runtime::` 20/20 and `^required_property_dry_run::` 18/18.
- `just lint` in `claudine/` and `darkmatter/`: pass (`claudine` rerun after the test splits).
- `just check-tier-coverage claudine` and `darkmatter`: 0 stranded.
- `just publish-skills` in `claudine/`: published `use-claudine`.

Cross-OS check (required: diagnostic and location text changed, and five packages changed). Each OS ran the full L1 suite of `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine`, and `claudine-cli` through `just cross-check <package> --os <os>`. All passed with no failures:

| OS | darkmatter | darkmatter-cli | darkmatter-lsp | claudine | claudine-cli |
| --- | --- | --- | --- | --- | --- |
| Windows | 15,121 passed | 3,416 passed | 2,727 passed | 8,268 passed | 7,999 passed |
| WSL2 | 15,204 passed | 3,438 passed | 2,733 passed | 8,367 passed | 9,436 passed |
| macOS | 15,205 passed | 3,440 passed | 2,734 passed | 8,367 passed | 9,435 passed |

Slow tests (two attempts, then report):

- Attempt 1 split this cycle's multi-spawn tests into one test per case, with every assertion kept:
        - `required_property_runtime::required_property_refusal_is_placed_at_its_declaration` (Linux package 5.45 s) became four tests at 0.9–1.2 s alone on Linux.
        - `required_property_dry_run::required_property_dry_run_union_and_reference_shapes_locate_the_declaration` (Windows package 6.8 s) became three tests.
        - `required_property_dry_run::required_property_dry_run_entry_prep_target_is_judged` (Windows package 8.8 s) became two tests; both are now 4.0–4.4 s in a Windows slice.
        - `required_property_runtime::required_property_of_an_arm_start_moves_away_from_launches_and_passes_completion` (Windows 5.26 s) became two tests: 2.5 s and 2.7 s on Windows.
- `required_property_dry_run::required_property_dry_run_earlier_shell_task_is_no_certain_error` is a single dry run: 7.9 s in the Windows package run, 4.2 s in a Windows slice, about 2 s on Linux. It is reported, not split.
- Still slow, all from before this cycle:
        - `required_property_dry_run::required_property_dry_run_task_initialize_set_matches_the_live_refusal`: Linux 4.2–4.4 s alone and 5.1 s in the package; Windows 7.5 s in a slice and 13.8 s in the package; WSL2 6.2 s.
        - `sequence_child_inputs_agreement::*` required-property cases: 5.0–5.7 s in the Linux package, about 5.2–5.4 s on Windows.
- Under package load, Windows and WSL2 report several new library and CLI tests at 5.0–5.3 s; the same tests run in about 2–3 s on Linux. This is contention, consistent with the historical cross-OS counts (Windows 2,314 and WSL2 2,117 tests at or above 5 s in this run's `claudine-cli` and other packages).
