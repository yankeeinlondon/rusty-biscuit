---
$schema: feature-review.yaml
ready: false
findings:
  - id: R4-F1
    priority: high
    description: Dry runs judge initializer-dependent files against stale filesystem state
    result: fixed
  - id: R6-F1
    priority: high
    description: Container lifecycle writes are missing from task-turn dry runs
    result: fixed
  - id: R6-F2
    priority: high
    description: Repeated file-dependent inputs reuse an obsolete value
    result: fixed
  - id: R6-F3
    priority: high
    description: Direct composition checks old structural fields after a self-rewrite
    result: fixed
  - id: R6-F4
    priority: high
    description: Sequence dry runs skip preflight checks on the invocation document
    result: fixed
  - id: R6-F5
    priority: low
    description: Frontmatter rewrites are reported as appends
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-27T18:24:12+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-6.md
previous: 2026-11-22-better-errors-and-dry-run/review-5.md
next: 2026-11-22-better-errors-and-dry-run/review-7.md
implemented-by: claude/opus
repaired-on: "2026-11-27T21:02:38+00:00"
---

# Review 6 — Better errors and a diagnostic dry run

**Production readiness is false.** The previous repairs handle frontmatter writes to other documents, combined destination patterns, and a single later task's input. One TOC approval reader still reports a file missing after the dry-run preview has correctly deferred it. The new findings cover container events, repeated inputs, self-rewritten structural fields, references in the invocation document, and misleading diagnostic wording.

## Previous Finding Verification

The instance IDs come from the [review 5 repair ledger](./review-5.md#finding-ledger). All earlier findings other than the carried TOC work were closed in reviews 2–5. No earlier review contains human rulings.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R4-F1 — Dry runs judge initializer-dependent files against stale filesystem state | R4-F1.15a–.15d | **partially fixed** | For .15a, Darkmatter's reference graph and renderer defer the missing TOC target, and a referenced sequence prompt exits 0 with that deferral. Direct compose and inline-compose still emit an error from approval discovery. For .15b, an appended H2 defers the heading check while an unrelated append leaves the empty-body error. For .15c, both glob and directory file links defer a matching creation, preserve the empty result for unrelated creation, and keep an existing-file listing after an append. For .15d, ordinary inclusions, repeated inclusions, fragments, and expression listings retain the shared checks. The launch document is opened before initialization, and location reads supply attribution. [Darkmatter public cases](darkmatter/lib/tests/l1/lifecycle_created_files.rs) · [Claudine reader fixtures](claudine/cli/tests/l1/dry_run_initialized_files.rs) | R4-F1.15a remains open at the TOC approval collector. |
| R5-F1 — Dry runs overlook frontmatter rewrites during initialization | R5-F1.1–.7 | **verified fixed** | Paired runs deferred all seven frontmatter verbs with literal and templated target names, and preserved the verdict for an unrelated target (.1). The shared Markdown read deferred `frontmatter`, `try_frontmatter`, and `validate_schema` (.2). A rewritten child deferred through `::file`, `prologue:`, and `epilogue:` (.3), and a rewritten task, group, catalog, nested sequence, root sequence source, or prompt deferred the corresponding graph or prompt check (.4). The Level 1 cases for a self-written `ready` value and a later initializer destination passed, as did the root-body early-stop control (.5). Existing-file existence, listings and plain targets remain observable. Raw code and Markdown readers use the content observation, which also covers a real frontmatter-backed title change. The data loader takes supported data formats (.6). Child reference interpolation deferred both through ordinary inclusion and `as_markdown` (.7). [Shared readers](darkmatter/lib/src/markdown/compose/expression/functions/fs.rs) · [Self-write fixtures](claudine/cli/tests/l1/dry_run_task_turn_writes.rs) | R6-F3 concerns direct reads of structural fields in the same document, beyond the expression and destination readers in .5. R6-F5 concerns the wording of the new deferrals. |
| R5-F2 — A repeated destination pattern can discard a content-changing write | R5-F2.1–.2 | **verified fixed** | Ensure then append, append then ensure, and append alone all deferred the existing inclusion and launched once live. Literal destinations gave the same result. Ensure-only and a pattern rooted elsewhere kept the empty-body verdict. The public session tests check absent-file choices and existing-file content, and the listing and existence predicates keep their existing rules. [Public observation tests](darkmatter/lib/tests/l1/lifecycle_created_files.rs) · [Write declarations](darkmatter/lib/src/markdown/compose/passive.rs) | None. |
| R5-F3 — A later task preview ignores files written by an earlier task | R5-F3.1–.5 | **verified fixed** | The 34 Level 1 task-turn cases, including the self-write cases above, ran inside the selected Claudine CLI suite. They cover earlier side-effect creation, append, JSONL append, and frontmatter change (.1), the preflight refusal for a missing static inclusion and a prompt's own initializer (.2), one file-dependent `with:` binding and an inline prompt (.3), reverse order (.4), and existing inclusion content (.5). Matching cases trace the real provider marker; unrelated cases preserve the refusal. [Paired CLI fixtures](claudine/cli/tests/l1/dry_run_task_turn_writes.rs) | R6-F1 identifies omitted lifecycle placements. R6-F2 identifies an occurrence lost when two bindings use the same expression. |

## Unblocked Findings

### R4-F1 — Dry runs judge initializer-dependent files against stale filesystem state (high, carried)

**Authority (spec).** [Preflight and dry-run parity](./spec.md#parity) requires a dependent check to stay unchecked when initialization writes a file the live command needs. [Severity](./spec.md#severity) reserves errors for proven failures.

**Class and invariant.** A filesystem check judges a target before the write that the live command sees. Quoting the same reference or composing it through the inline route leaves the result dependent on initialization. Removing the matching write restores the missing-target verdict unless an existing fallback or `false` settles the selection.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.15a | Darkmatter approval discovery, reference graph, and TOC preview | `::toc-linking ./gen/facts.md`, with root `initialize` ensuring that file contains `## New`. Compare an unrelated ensure, a quoted fallback chain, and a chain ending in `false`. | Direct compose reports an unchecked transclusion and a TOC error, then exits 2. Live compose exits 0 with one launch. Inline-compose likewise reports an error, while live reaches the provider. The referenced sequence route, existing fallback, and optional-miss behavior agree with their respective live boundaries. A sequence step that composes its own root body exhibits the same approval error as direct compose. The graph and preview already honor the file write. | Approval discovery must also defer the missing primary target when it can be created. Preserve a real missing-target error, fallback selection, and optional suppression where those decisions are settled. |
| R4-F1.15b | Heading read, generated links, and body verdict | Append an H2 to the blank target or another file. | Matching dry run defers and live launches. The unrelated write preserves the empty body. | Keep those verdicts. |
| R4-F1.15c | `::file-links` glob and directory listings | Create a selected Markdown file, create it outside the listing, or append to an existing listed file. | Matching creation defers. Unrelated creation keeps the empty result. An existing-file append leaves the listing observable. | Keep those verdicts. |
| R4-F1.15d | Other readers from the prior ledger | Repeated and ordinary includes, section and code directives, fragment checks, listings, root loading, and attribution. | The existing reader fixtures passed. Root loading and attribution follow the earlier boundaries described in the verification table. | Keep those boundaries. |

Have Darkmatter's approval collector use the same pending-target decision as its reference graph before calling the strict TOC target resolver. An already proven syntax error remains an error. [Approval collector](darkmatter/lib/src/markdown/compose/preflight/collect.rs#L1153) · [Shared TOC decision](darkmatter/lib/src/markdown/compose/toc_linking/mod.rs#L115)

### R6-F1 — Container lifecycle writes are missing from task-turn dry runs (high)

**Authority (spec).** [Preflight and dry-run parity](./spec.md#parity) requires a later check to defer when an earlier task writes a file it needs. [What runs and what does not](./spec.md#what-runs-and-what-does-not) applies the same rule to lifecycle values a later check needs.

**Class and invariant.** The write inventory omits lifecycle stacks at container boundaries. Moving a file creation from a standalone side-effect task to a completed container's event preserves its effect on a following reader. Moving the creation to an unrelated file, or after the reader, preserves the reader's original verdict.

The Claudine task walk records writes from `side_effect:` and referenced prompts. It already has the parsed lifecycle stacks of groups and nested sequences, but its file-write collector skips those task types. The root `start` event also fires before task turns and is absent from their observations. These omissions affect the shared file observation used for later bindings, schema inputs, and previews. [Task write collector](claudine/lib/src/composition/sequence/preflight/check.rs#L440) · [Container lifecycle fields](claudine/lib/src/composition/sequence/preflight/shape.rs#L367) · [Preview boundary](claudine/cli/src/commands/document_check/preview.rs#L84)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F1.1 | Root events and first prompt | Root `start` creates the file in the reader's `file_exists` condition. Compare `initialize`, `success`, `finalize`, and an unrelated path. | The matching `start` reports an empty prompt, then live exits 0 with one launch. `initialize` correctly defers. `success` and `finalize` occur after the reader and both commands keep its empty verdict. | Include `start` in the task-turn observation while retaining the earlier preflight view and the later completion boundary. |
| R6-F1.2 | Nested sequence lifecycle and following sibling | Put the same ensure in `initialize`, `start`, `success`, or `finalize` on an inline list, a referenced sequence, and a sequence reached through a task file. | Every matching case reports `dm.compose.empty_body` in dry run and exits 0 with two launches live. Unrelated writes preserve the real failure of the reader. | Defer the following reader's condition once the container can have written the file. |
| R6-F1.3 | Group lifecycle and following sibling | Repeat those event and declaration probes on an inline group, a referenced group, a group reached through a task file, and a selected group-catalog entry. | The same false empty-body result occurs in every matching case. Live launches both prompts and exits 0. Unrelated writes preserve the reader's failure. | Use the group's own event writes at the same boundary as other completed tasks. |
| R6-F1.4 | Child's turn inside a container | Move the reader inside the group or nested sequence. Compare entry events and completion events. | Matching `initialize` and `start` give a dry-run empty-body error and one live launch for both container kinds. Unrelated entry writes and both completion events preserve the live refusal. | Carry entry writes into the child's task-turn view. Keep completion events outside that view. |
| R6-F1.5 | Existing writer routes and sequence preflight | Use a side-effect row, a prompt's `success`, an ordinary child task in a group or nested sequence, or a missing static include inspected before that writer. | The repaired routes defer the later expression read. The matching live runs launch. The missing static include still stops before any task dispatch. | Preserve the existing task-turn and preflight boundaries. |

Feed the parsed container stacks into the existing write declarations at entry and completion. Reuse the task-turn view at its existing consumers. Keep the documented scope of declared writes and event placement.

### R6-F2 — Repeated file-dependent inputs reuse an obsolete value (high)

**Authority (spec).** [Preflight and dry-run parity](./spec.md#parity) requires each dependent check to stay unchecked when the live task reads a file an earlier task writes. [The collector](./spec.md#the-collector) requires distinct task occurrences to remain independent.

**Class and invariant.** Deduplication for display is used as evidence that an evaluation did not defer. Reusing an expression in another binding, renaming its receiving field, and adding redundant parentheses should yield the same binding verdict. Switching to a path the writer never creates should keep a settled false value.

In Claudine's `record_prompt_reference`, a second evaluation marks an input as late only if the deferral count grows. A fork of Darkmatter's session copies file declarations and shares the inner state. The recorder stores each deferral once. A second identical expression consequently retains the preflight value and passes it to the input checker and preview. The initial evaluation uses the same count test for writes by the root initializer. [Claudine input evaluation](claudine/lib/src/composition/sequence/preflight/mod.rs#L3059) · [Darkmatter session fork and count](darkmatter/lib/src/markdown/compose/passive.rs#L324) · [Deferral deduplication](darkmatter/lib/src/markdown/compose/passive.rs#L591)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F2.1 | Task-turn binding for two occurrences | Create `gen/facts.md` in a side-effect task. Two later tasks use `with: { ready: "{{ file_exists('gen/facts.md') }}" }` and a prompt gated on that value. Reuse the same prompt, use a different prompt, or rename the receiving field. | The first binding defers. The second receives the old false value, gives an empty-body error, and makes dry run exit 2. Live exits 0 with two launches. Parentheses around only the second expression make dry run exit 0. A genuinely unrelated second path preserves the second task's failure. | Record the dependency for both bindings, independent of expression spelling, receiving field, or prompt identity. |
| R6-F2.2 | Two bindings in one occurrence | One task binds the same expression to `other` and `ready`; the prompt reads the field whose evaluation comes second. | The prompt reports empty in dry run. Live launches once. | Both bindings defer within the same task. |
| R6-F2.3 | Input validation and both preview modes | Use the repeated value in an enum input, or in the deciding block of a chained or inline prompt. | The stale `no` produces `dm.schema.constraint` for an enum accepting only `yes`, or `dm.compose.empty_body` in either preview mode. Both tasks launch live in all three matching cases. | The task-turn input validator and both preview modes receive the late binding. |
| R6-F2.4 | Initial binding for a file written by root initialization | Move the write to the root's `initialize` and let both tasks bind the same expression, returning `yes` or `no` from the file's existence. | The second task reports `dm.compose.empty_body` and dry run exits 2. Adding equivalent parentheses to the second expression makes dry run exit 0. Both matching live runs launch twice. The unrelated writer keeps the real false condition. | Each initial evaluation must also observe its own deferral. |
| R6-F2.5 | Provider selection and dependent model check | Reuse a file-dependent expression that selects Goose in an earlier input and a later `with.agent`. Use a matching initializer, equivalent parentheses, or move the write to a task. | When the root initializer writes the file, the second occurrence is rejected as an unknown provider and live launches twice. Parentheses make both provider and model requirement unchecked. With a task-turn writer, both commands correctly refuse the earlier provider choice. | Defer provider selection and its model check when the initial value is unknown. Retain the separate early selection result for writes that occur only after preflight. |
| R6-F2.6 | Approval reference | Keep the file absent at approval time and use a missing static inclusion before the earlier task writer. Inspect the approval binding handed to document discovery. | A missing static include still refuses before any task runs. The task-turn scan leaves the approval reference's preflight binding intact. | Keep approval on its own observation and record each initial deferral before handing the binding to the discovery pass. |

Use a fresh recording scope for each initial and task-turn value evaluation while sharing file declarations and observed sources. Keep report deduplication at the report boundary.

### R6-F3 — Direct composition checks old structural fields after a self-rewrite (high)

**Authority (spec).** [What runs and what does not](./spec.md#what-runs-and-what-does-not) says values written by a lifecycle event stay unchecked when a later check needs them. [Severity](./spec.md#severity) requires a proven failure.

**Class and invariant.** A consumer reads the stored field directly and bypasses the known-write observation. Spelling the self-target as `doc.md` or `./doc.md` preserves that dependency. Writing the same field to another file leaves the invocation document's original verdict in force.

The CLI puts rewritten keys in the expression session. Claudine's reference walk, preflight discovery, and inline prompt extraction can read original authored fields directly. For example, replacing a missing `prologue:` in the invocation document with an existing one in `initialize` works live, yet dry run still reports the missing old prologue. [Root rewrite observation](claudine/cli/src/commands/document_check/mod.rs#L473) · [Reference and approval passes](claudine/cli/src/commands/document_check/preview.rs#L197) · [Inline preparation](claudine/lib/src/composition/prepare.rs#L1727)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F3.1 | Direct and inline reference walks for `prologue:` and `epilogue:` | Start with a missing path. Rewrite the field to an existing Markdown file in the invocation document, using both `doc.md` and `./doc.md`, then in a sibling document. | Dry run reports `dm.reference.missing_transclusion` in all cases. Matching compose exits 0 with a launch; matching inline-compose reaches the provider. Both unrelated live controls refuse before launch. | Defer each selected structural field on a self-write. Keep other independent references and the unrelated-file refusal. |
| R6-F3.2 | Inline `prompt:` extraction and body verdict | Replace an empty inline prompt with `Read.` during initialization, using both self-target spellings, then direct the same action to a sibling. | Dry run reports empty in both cases. With the self-write, inline-compose dispatches once, then the fake provider leaves the artifact unchanged. The sibling control never dispatches. | Leave the dependent prompt and empty-body verdict unchecked for the self-write. |
| R6-F3.3 | Early decisions and already supported consumers | Compare the same self-rewrite on `agent`, `$schema`, and the root `sequence:` reference with the fixed `ready` and later destination cases. | The first three cases refused on the original value in both modes, with no provider launch. Ordinary reads of rewritten `ready` and a later initializer destination correctly defer where the live run uses them. | Keep those observed boundaries and apply the pending-key rule where direct composition rereads structural fields. |

Make the known rewritten keys available where direct and inline preparation select these fields. Preserve the independent checks on the rest of the document.

### R6-F4 — Sequence dry runs skip preflight checks on the invocation document (high)

**Authority (spec).** [Dry-run goals](./spec.md#goals) and [Preflight and dry-run parity](./spec.md#parity) require the dry run to report a preflight failure it can prove. A root document with explicit `prompt:` tasks and a missing inclusion can fail before any task launches.

**Class and invariant.** A sequence-wide preflight reader has no dry-run caller when the sequence does not compose the invocation document as a task. Moving a root inclusion between the supported body and frontmatter forms should preserve the preflight finding. Providing its target should make the error disappear, or leave the reference unchecked when initialization supplies it.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F4.1 | Invocation document body discovery | One explicit prompt task. Put a missing local target in the root body as `::file`, `::code`, or `::toc-linking`. Then create the target. | Each missing case exits 0 with no dry-run finding, and exits 1 live before any launch. Each existing-target control exits 0 in both modes. With a matching initializer, live launches and dry run is silent about the dependent root read. | Report the located missing reference under the invocation document while retaining the named task's independent findings. |
| R6-F4.2 | Invocation document frontmatter discovery | Make the same change through `prologue:` or `epilogue:`. | Missing root sections also give a clean dry run and a live refusal before launch. Present targets proceed. | Report the same proven reference failure at the authored field. |
| R6-F4.3 | Invocation document inline prompt | Put the same missing directives inside the root's `prompt:` while its sequence task points to another prompt. | The inline root has the same clean dry run and live refusal. A present target proceeds and an initializer-provided target launches live without a dry-run deferral. | Check the root's selected inline surface. |
| R6-F4.4 | Other independent preflight checks and ordering | Use `{{ 10 / divisor }}` in the root with zero and nonzero divisors, an unterminated block, an empty root body with an explicit task, or a root failure with no tasks. Also move a file writer from `initialize` to `start` or to a task. | Zero and the unterminated block both produce a live refusal and a clean dry run. The nonzero and empty-body controls launch. An empty plan does not reach a per-step probe. The later writers cannot rescue the preflight reference. | Retain existing permissive empty-body and empty-plan behavior. Report proven failures from the passive per-step probe using preflight state. |
| R6-F4.5 | Other document placements | Move the directive from the invocation document to a task prompt or a referenced container document used only to declare tasks. | A referenced prompt or a step that composes the root's own body already gets reference checks. In a referenced sequence, a selected root sequence source, a group file, and a group catalog with explicitly referenced prompts, all five missing references were irrelevant to the declarations and both runs proceeded. | Apply the root check at the live boundary, independent of task previews, and only for documents that boundary reads. |

Reuse the passive sequence preflight checks for the invocation document even when every task names a different prompt. Keep the finding under the document and avoid reporting it twice when a task also composes that body. The live sequence-wide probe checks that document for each step and allows an empty body when the step names another executable. [Live step probe](claudine/cli/src/commands/wrap/sequence/phase1c.rs#L343) · [Dry-run sequence walk](claudine/cli/src/commands/document_check/tasks.rs#L120) · [Prompt reference check](claudine/cli/src/commands/document_check/preview.rs#L197)

### R6-F5 — Frontmatter rewrites are reported as appends (low)

**Authority (spec).** [The finding record](./spec.md#the-record) says the message must name a proven cause. An initializer containing `set_frontmatter: [gen/facts.md, ready, true]` correctly defers `frontmatter('gen/facts.md').ready`, but its JSON diagnostic says the run “appends to” the file. It replaces a frontmatter value. Use wording that covers all existing-file changes, such as “the run changes its contents before this point.” [Darkmatter deferral reason](darkmatter/lib/src/markdown/compose/passive.rs#L148)

## Blocked Findings

None. Each repair follows the existing spec and stop points.

## Recurrence

- **R4-F1** carries the TOC portion of review 5's R4-F1.15a. Its graph and preview now defer correctly. Approval discovery was the remaining consumer of the same selection rule.
- **R6-F1** is a newly found sibling of review 5's R5-F3. That sweep reached the writer and later prompt as individual tasks. It needed the root and container lifecycle entry and completion boundaries too.
- **R6-F2** is a regression introduced by the R5-F3 repair. The one-binding test passed. Repeating the input exposed reuse of the same deferral record, first across tasks and then within a task. The same decision in the initial pass still loses a repeated dependency on a root initializer. Review 1's R1-F7 addressed occurrence-local schema findings from a separate producer.
- **R6-F3** is a newly found sibling of review 5's R5-F1.5. The self-write repair covered expression reads and subsequent destinations. Structural field selection and the readers that run before or after initialization needed the same boundary check.
- **R6-F4** is a newly found sibling of review 2's R2-F1 independent-reference work. That sweep exercised the task prompt and recovery preview. The root's document discovery can refuse before those previews even when all tasks use external prompts.
- **R6-F5** follows the R5-F1 extension of the content-change reason from append operations to frontmatter rewrites. The verdict is deferred as intended, but the explanation kept the earlier append wording.

## Input Robustness Matrix

The repair consumes already-parsed lifecycle actions. It adds file-write and binding decisions after loading. The existing load-bearing inputs remain in the review scope. Invalid required shapes produce a located error and no dispatch or publication. Where the loader can isolate an invalid row, valid sibling rows remain checkable.

| Loader or validator | Defined exceptions and evidence |
| --- | --- |
| Sequence and task data | An explicit empty sequence is an empty plan. A missing sequence is a finding. Selected foreign rows can contain scalar or nameless task data. `with: {}` supplies an empty overlay. The public graph cases cover absent, null, and wrong whole or element types, including all-invalid and mixed lists. Loader controls cover duplicate keys, trailing content, JSON5 syntax, and JSONL blank lines. [Public graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Schema-derived keys | Tasks may retain ordinary step data. Group `fail_fast` is valid. Removed keys are refused even when the author supplies null. Claudine and Darkmatter's editor cases exercise occurrences, diagnostics, and ranges. [Claudine cases](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs) |
| Darkmatter permission configuration | Absence and YAML null use the configured scope's defaults. An empty mapping expands those defaults, and an explicit empty file-read list replaces its default. The public field and loader tests cover malformed types, elements, keys, and documents. [Field tests](darkmatter/lib/tests/l1/config_fields.rs) · [Loader tests](darkmatter/lib/tests/l1/config_load.rs) |
| Claudine invocation configuration | An absent user configuration uses passive defaults without creating a file. The CLI fixtures cover independent checks and a single located report for invalid configuration through all three routes. [CLI wiring](claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs) |

The read paths were checked for permissive serde defaults, absence conflated with null, filtered invalid list entries, and ignored parse failures. The new checks operate on parsed lifecycle writes. They do not introduce a new document loader.

## Verification

| User-facing requirement | Strongest evidence |
| --- | --- |
| Consolidated plain and JSON reports, authored order, stable codes, error-message coverage, stream and exit contracts | Level 1 Claudine CLI snapshots and registry guards. Darkmatter Level 1 combined reports and byte-identical reference JSON baselines. |
| Passivity, provider and input eligibility, permissions, redaction, and independent previews | Level 1 fixtures with dispatch markers, loopback request counts, terminal-state injection, and paired dry/live commands. Level 2 detached tmux verified the dry run never prompted for shell approval. The mismatched verdicts are listed above. |
| Earlier and later live boundaries, persisted failure identity, retry, and task order | Level 1 typed preflight baselines and direct dry/live fixtures. Level 2 detached tmux verified the early-stop note, report, and exit status. |
| Shared source observations, schema keys and editor parity | Level 1 filesystem-open and schema-preparation counters, schema-key occurrences, public graph results, and DMLS comparison cases. |
| Terminal rendering | Level 2 detached tmux captured red SGR and an OSC 8 link in the typed proxy block. The feature specifies no OS keyboard behavior. |

The selected Linux runs passed 837 Claudine CLI tests, 57 distinct Claudine library tests in the graph and initializer suites, and 166 Darkmatter tests across two runs. Each recorded zero tests at five seconds or longer. The three selected Claudine Level 2 tmux cases executed and passed. The initial area-level Level 2 command also sent the Claudine CLI-only filters to the generator and failed the required-backend proof there with zero selected tests. The focused rerun of the same three CLI cases passed with all backend executions recorded. Cross-OS evidence remains with CI.

## Repair

> **started at:** 2026-11-27T21:02:38+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R4-F1 | Dry runs judge initializer-dependent files against stale filesystem state (carried TOC approval). Class: a filesystem consumer resolves a reference strictly against the pre-initialization filesystem instead of the shared pending-write decision. | fixed | All children fixed or kept. The sweep found the other strict resolvers already consult the pending-write decision: `::file`, `::code`, `prologue`/`epilogue` in the preflight walk, the TOC engine and reference graph, `::file-links` (the graph has no target, and the engine uses `file_links::changes_at_launch`), and `validate.rs`. These are clean. DMLS never holds a dry-run session, so it is clean too. |
| R4-F1.15a | Approval discovery defers a missing `::toc-linking` primary target the root initializer creates (direct compose, inline-compose, sequence root body step); real miss, fallback, and `false` keep their verdicts | fixed | `preflight/collect.rs` asks `toc_linking::changed_at_launch` before the strict `resolve_target_chain`. Disabling it fails Darkmatter `lifecycle_created_files::approval_discovery_leaves_a_created_toc_target_to_launch` and four paired CLI rows. Paired cases in `dry_run_initialized_files`: direct, inline, root-body step, fallback chain, optional chain, missing-fallback chain. A new control, `a_malformed_toc_directive_stays_an_error_beside_a_created_target`, keeps `dm.toc_linking.invalid_level` as an error; the live run exits 1 with no launch. |
| R4-F1.15b | Heading read, generated links, body verdict keep their verdicts | fixed | `an_appended_toc_target_leaves_the_body_verdict_to_launch`: a matching append is not checked and launches; an unrelated append gives `dm.compose.empty_body`. |
| R4-F1.15c | `::file-links` glob/directory listings keep their verdicts | fixed | CLI `a_file_listing_the_initializer_extends_is_not_checked`; Darkmatter `a_file_listing_the_run_may_extend_is_left_unchecked` (glob, directory, existing-file append). |
| R4-F1.15d | Other readers from the prior ledger keep their boundaries | fixed | The prior reader fixtures in `dry_run_initialized_files` (148) and Darkmatter `lifecycle_created_files`/`toc` (111) pass. |
| R6-F1 | Container lifecycle writes are missing from task-turn dry runs. Class: a write inventory omits lifecycle stacks at an execution boundary, so a reader after that boundary is judged against pre-write state. | fixed | `check.rs::note_task_writes` now declares `Group`/`Sequence` completion events (`success`, `blocked`, `failure`, `finalize`, the loop gate, `cancelled`). `note_container_entry_writes` declares `initialize`/`start` before children are walked, and the root's `start` is now declared. The event order was read from `task/group.rs::run_group_container` and `wrap/sequence/mod.rs:719`. Sweep: every writing verb (`ensure_file`, `append_line`, `append_jsonl`, `set_`/`merge_`/`delete_frontmatter`) passes `every_writing_verb_in_a_container_event_reaches_its_boundary`. Referenced Markdown sequence documents and nested containers are covered. A root `sequence: child.yaml` is clean by construction. Decision: a group leg sees writes from earlier-listed legs as possible writes, so its readers are not checked; an earlier leg never sees later writes (`a_group_leg_reads_the_writes_of_the_legs_before_it`). Isolating legs was rejected because it could report false errors. |
| R6-F1.1 | Root `start` writes reach task-turn observations; `success`/`finalize` stay after the reader | fixed | Paired CLI root `start`/`initialize` cases, each with an unrelated control; `success`/`finalize` keep empty-body. Lib `root_event_turns!` (5). |
| R6-F1.2 | Nested sequence (inline, referenced, via task file) lifecycle writes defer a following sibling | fixed | CLI `following_sibling!`: 4 events × 3 routes, each with an unrelated control; lib `container_event_turns!` (16). |
| R6-F1.3 | Group (inline, referenced, via task file, catalog entry) lifecycle writes defer a following sibling | fixed | The same `following_sibling!` matrix over 4 group routes, each paired dry/live. |
| R6-F1.4 | Container entry writes reach a child's turn; completion writes do not | fixed | CLI `child_turn!` (7 routes); `a_containers_start_write_leaves_a_childs_with_value_unchecked`. |
| R6-F1.5 | Existing writer routes and sequence preflight boundaries preserved | fixed | Side-effect, prompt `success`, and child-task writers still defer. `a_root_start_write_does_not_create_an_inclusion_before_preflight`, `a_nested_lists_start_write_…`, and `a_groups_initialize_write_…_before_preflight` still refuse with `missing_transclusion`. |
| R6-F2 | Repeated file-dependent inputs reuse an obsolete value. Class: deduplicated report state is used as evidence of whether a particular evaluation deferred. | fixed | `PassiveSession::recording_scope()` / `DeferralScope` replaces `mark`/`deferrals_since`. Each scope keeps every deferral, duplicates included, and sees records made through forks; the session list deduplicates for the report only. Simulating the old first-time-only rule failed 15 CLI cases and the `.5` cases, while every parentheses and unrelated control still passed. Sweep: `frontmatter_interpolation.rs` and `prepare.rs::section_deferred`/`dry_run_deferred_schema` were converted, with tests (`a_second_value_holding_the_same_span_is_deferred_too`, `an_empty_body_is_empty_after_another_preparations_unread_prologue`, `a_schema_template_deferral_counts_only_in_the_preparation_that_made_it`). `preview.rs` passes, `darkmatter-cli combined.rs`, and `deferred_span_in` are clean: each uses a fresh session or a text lookup. |
| R6-F2.1 | Two task occurrences binding the same expression both defer | fixed | CLI `after_a_task_write::{same_prompt, other_prompt, renamed_field, in_parentheses}`; `unrelated_second_path` still fails. Lib `check_tree::two_tasks_binding_one_expression_*`. |
| R6-F2.2 | Two bindings in one occurrence both defer | fixed | CLI `*::two_bindings_in_one_task` (1 launch); lib `two_bindings_in_one_task_after_*`. |
| R6-F2.3 | Input validation and both preview modes receive the late binding | fixed | CLI `*::enum_input` (unrelated gives `dm.schema.constraint`), `*::chained_block`, `*::inline_block`. |
| R6-F2.4 | Initial evaluation for a root-initializer write records each occurrence's deferral | fixed | CLI `after_a_root_initialize_write::*` (9 cases, including parentheses parity); lib `*_after_a_root_initialize_write_*`. |
| R6-F2.5 | Provider selection and model check defer when the initial value is unknown | fixed | `predict_provider` returns "decided at launch" when its own scope deferred. CLI `a_repeated_agent_after_a_root_initialize_write_is_decided_at_launch`, `an_agent_after_the_same_input_*`, `an_agent_in_parentheses_*`, and `an_agent_after_the_same_input_in_one_task_*` leave provider and model unchecked. `a_repeated_agent_after_a_task_write_is_refused_before_any_task` keeps the early refusal. |
| R6-F2.6 | Approval reference keeps its own observation and records each initial deferral | fixed | First-evaluation deferrals reach `PromptReference::deferred_with` before discovery (lib `late_bindings`). CLI `a_missing_static_inclusion_beside_repeated_bindings_refuses_before_any_task`: dry exit 2; live exit 1 with 0 launches. |
| R6-F3 | Direct composition checks old structural fields after a self-rewrite. Class: a consumer reads a stored frontmatter field directly and bypasses the pending rewritten-key observation. | fixed | Darkmatter `declare_rewritten_field`/`rewritten_field`/`deferred_section` are used by `transclusion/engine.rs`, `preflight/collect.rs`, and `reference/graph.rs`; Claudine `prepare.rs::rewritten_prompt`, `document_check/mod.rs`, and `preview.rs`. Paired runs established the order. Read after `initialize`: `prologue`, `epilogue`, inline `prompt`, `ignore_invalid`, `interactive`. Decided before it: `agent`, `model`, `$schema`, root `sequence:`, a sequence root's `prologue:`. Sweep fixes: `ignore_invalid` false→true, and `interactive` (the dry run gave a false `composition.model_required`; now not checked via `selection.rs::interactivity_rewritten`, with 2 paired modules). Clean: `ignore_invalid` true→false keeps a warning, and the live self-write refuses, so no false error; `loop:` is parsed before `initialize`; `title` and TOC options are never read from frontmatter. |
| R6-F3.1 | `prologue:`/`epilogue:` rewritten in the invocation document defer (both self spellings); sibling-file control refuses | fixed | 8 paired modules, 16 tests: both fields × `doc.md`/`./doc.md` × compose/inline-compose, plus a `{{ self }}` destination. An independent `::file` is still refused, and every sibling control refuses. |
| R6-F3.2 | Inline `prompt:` rewritten in the invocation document leaves the prompt/empty-body verdict unchecked | fixed | Both spellings plus a templated case, each paired with an empty-body control; lib `an_inline_prompt_rewritten_in_the_document_itself_is_left_to_launch`. |
| R6-F3.3 | `agent`, `$schema`, root `sequence:` early decisions and `ready`/destination cases keep their boundaries | fixed | Both spellings for all three, plus `model`: both modes refuse with no launch. The `self_ready` and R5-F1 destination cases pass. |
| R6-F4 | Sequence dry runs skip preflight checks on the invocation document. Class: an invocation-wide preflight reader that refuses before any launch has no dry-run caller. | fixed | `document_check/tasks.rs::probe_root` mirrors `phase1c.rs::run_phase_1c_attempt`: one composition per top-level step with its `seq` binding, stopping at the first refusal; `allow_empty_body`; preflight state only. It is skipped when advisory, for an empty plan, when the root owner fails, or when a step already composes the root. Disabling it fails all 18 refusing or deferred cases; the 13 controls pass. Sweep siblings, each paired dry/live with tests: invalid `--timeout`/`--step-timeout`/`--stall-timeout` (`dry_run_duration_flags.rs`, 12 cases, `composition.lifecycle_invalid`); interactivity parity (row R6-F4.6); provider-tail mismatch, the shell blacklist, the looping root probe, and wrapper identity (rows R6-F4.7–.10). |
| R6-F4.1 | Root body `::file`/`::code`/`::toc-linking` missing target reported under the invocation document | fixed | `dry_run_root_probe.rs`: missing → located error under `seq.md`, live exit 1 with 0 launches; present → clean with 1 launch; initializer-created → not checked and launches. `root_and_task_findings_are_both_kept`. |
| R6-F4.2 | Root `prologue:`/`epilogue:` missing target reported at the authored field | fixed | Missing → error at the field's line; present → clean. Paired dry/live. |
| R6-F4.3 | Root inline `prompt:` surface checked | fixed | Missing, present, and initialized inline cases give the same outcomes as `.1`. |
| R6-F4.4 | Other independent preflight failures (division by zero, unterminated block) reported; empty-body/empty-plan permissive behavior kept | fixed | Division by zero (including step-2-only) and an unterminated `::block` are errors. Nonzero divisor, empty body, and empty plan are clean. A divisor fixed by `initialize` is not checked. A `start` or task writer still errors, as in the live run. |
| R6-F4.5 | Only documents the live boundary reads are checked; no duplicate with a body step | fixed | Referenced sequence, root sequence source, group file, and group catalog are clean in both modes. A body step gives one row. `a_task_prompt_reference_is_the_tasks_alone`. |
| R6-F4.6 | (sweep) The dry run's interactivity decision differs from the live command's | fixed | `selection.rs::session_interactivity` shares `SharedComposeArgs::resolve_session_interactivity` with the live route (setter, then `with:`, then document). This fixes false `composition.model_required` for `sequence -i`, `with: interactive`, and `-c interactive=…`. Inline interactive refusal: new code `composition.inline_interactive_unsupported` from shared `interactivity::inline_interactive_refusal`; a self-rewrite is not checked. Document interactive plus timeout: new `composition.interactive_timeout_conflict`. `-i` with `--timeout`/`--step-timeout` is now a clap conflict, so both modes exit 2 with a usage message; the live exit changes 1→2, per the spec's usage-error contract. The misleading sequence hint was corrected. Evidence: `dry_run_interactive_session.rs` (33 paired tests); `dry_run|error_guards|registry` 1142 passed. |
| R6-F4.7 | (sweep) Provider-tail mismatch refused live with an untyped error, missed by the dry run | fixed | Typed `ProviderTailMismatch` / `composition.provider_tail_mismatch` raised from `SwitchContext::check`, which also covers retry, proxy, and resume launches. The dry run uses `selection.rs::check_provider_tail`. `dry_run_launch_refusals.rs` paired cases, a code fixture, and snapshots. |
| R6-F4.8 | (sweep) Built-in shell blacklist refusals for `shell:` tasks, lifecycle `shell`, body `::shell`, and a `$( … )` sequence source missed by the dry run | fixed | The dry run applies the same blacklist functions (`Loader::judge_blacklist`, `document_shell_blacklist`, `shell_source_blacklist_refusal`) and reports the existing `composition.shell_approval` (reason `blacklisted`). No new code was added: the live code was already typed, so splitting the family was rejected. Marker files prove nothing ran. The blacklisted-source hint no longer offers approval (`a_refused_shell_sources_hint_follows_its_reason`). |
| R6-F4.9 | (sweep) Looping root: the live probe binds no `loop` while the dry run deferred it | fixed | `preview.rs::prepare_unlooped` composes the probe without `loop`, as the live run does. `loop.count + 1` is an error in both modes; `{{ loop.count }}` is clean. The same fix applies to a root-body step. |
| R6-F4.10 | (sweep) Wrappers report the catch-all `composition.failed` to lifecycle handlers instead of the inner typed cause | fixed | Shared `render/mod.rs::carried_identity` for `SequenceTaskPromptLaunch`, `LoopIterationFailed`, `LifecyclePrepFailed`, `SequenceTaskTimeoutInvalid`, `PreFlightShellAuditFailed`, `LoopEvaluationFailed`, and `SequenceShellFailed` (`Refused` cause, through the extracted `preflight.rs::shell_approval_refusal`). `ModelRequired` is now typed. Tests: lib `every_location_wrapper_speaks_with_its_cause`; CLI `lifecycle_wrapper_identity.rs` (`prep`, timeout, a refused shell source reaching `blocked` with its reason). Other wrappers are clean: their causes have no Claudine code, or they already delegate. Docs: `error-architecture.md` rule 7, plus a `failure`/`blocked` handler example in `sequences.md`. |
| R6-F4.11 | (sweep) `claudine errors` wraps a registered code longer than the shared 40ch column cap, so the author cannot copy it (surfaced by `composition.inline_interactive_unsupported`) | fixed | `commands/errors.rs` sizes the Code column from the widest backticked code, without the function-signature cap. `errors_command::errors_default_lists_every_code_contiguously` failed before the fix and now passes (5/5 `errors_command`). |
| R6-F5 | Frontmatter rewrites are reported as appends. Class: a deferral reason names a narrower cause than the one established. | fixed | `DeferralReason::ChangedAtLaunch` and its doc comment now say the run changes the file's contents. Grep found no other "appends to" wording in source, tests, snapshots, or docs. |
| R6-F5.1 | Content-change deferral reason wording covers frontmatter rewrites and appends | fixed | `a_frontmatter_rewrite_is_reported_as_a_change_not_an_append` asserts "whose contents the run changes before this point" and no "append". |

### Outcome

**Complete.** Elapsed: about 5 h 35 min (2026-11-27T21:02:38Z to 2026-11-28T02:38Z).

Parent findings: 6 total = 6 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R4-F1, R6-F1, R6-F2, R6-F3, R6-F4, R6-F5). The sweep found 6 more defects, rows R6-F4.6–.11, and all are fixed. No row is open.

Verification on Linux, run after the final change with no subagent running:

- `just test` (claudine): 14290 passed, none at or above 5 s.
- `just test` (darkmatter): 18602 passed, none at or above 5 s. Darkmatter source did not change after this run.
- `just lint`: passes in both claudine and darkmatter.
- `just test-l2` (claudine): 296 passed, none at or above 5 s.
    - `level2_lifecycle_dispatch::level2_lifecycle_dry_run_fires_no_lifecycle_events_and_no_proxy_traversal` now expects the dry run to report the blacklisted `start` command, which the real run refuses (R6-F4.8). It still proves no event fires.
- `just check-tier-coverage`: 0 stranded tests in claudine and darkmatter.
- `just slow-tests fresh`: fresh.
- `just publish-skills`: run in both areas.
- Test-placement gate: `document_check/preview.rs` had grown past 800 production lines. The preview marks now live in `preview/marks.rs`.

Cross-check on native Windows (`just cross-check claudine-cli --os windows`):

- The first run had 5358 of 5360 passing. The 2 failures were new tests whose `$( … )` source used `echo`, which is not a program on Windows, and `cmd` is blacklisted. On Windows those tests now use `hostname`, and all 4 `shell_source` tests pass.
- The same run had 42 tests at or above 5 s.
    - Fixed: the new paired tests and `dry_run_discovery_shapes`. The fake provider is now hard-linked rather than copied, so Defender does not rescan it. The refused-shell-source cases are split into separate tests. `SHELL` is removed from the discovery fixtures so `has_alias` does not start a login shell. The `os` skill records these facts.
    - Each touched test now takes 3.91 s or less run one at a time on the rig (`-j 1`), and 5.1–5.9 s in a parallel run on the rig's 12 cores, under the 10 s allowance for a loaded host.
    - The remaining Windows-slow tests are in modules this cycle did not change (doctor, context_command, compose_caller_file_provenance, and others). Native Windows is covered by the nightly.

