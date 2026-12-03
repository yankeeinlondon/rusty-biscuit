---
$schema: feature-review.yaml
ready: false
findings:
  - id: R22-F1
    priority: high
    description: Empty prompt diagnostics attribute mixed content to excluded blocks
    result: fixed
  - id: R22-F2
    priority: high
    description: The Darkmatter compose warning drops the empty body's location and fix
    result: fixed
  - id: R22-F3
    priority: high
    description: Denying the empty-body warning drops its location and fix
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.2-sol
created: "2026-11-29T11:23:07+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-22.md
previous: 2026-11-22-better-errors-and-dry-run/review-21.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-29T11:33:41+00:00"
next: 2026-11-22-better-errors-and-dry-run/review-23.md
---

# Review 22 — Better errors and a diagnostic dry run

All three review 21 repairs are verified. The feature is not production ready. A shared empty-body diagnosis overstates what composition proved, and two Darkmatter terminal paths omit the source and edit already present in the structured finding.

## Observable promises

| What a caller should see | Changes that should preserve it | Changes that should alter it |
| --- | --- | --- |
| An empty prompt explains the established cause and offers an edit to the input that supplied it. | Move the same content into an inline property, a separate prompt, a group leg, or a nested sequence. Keep the correct task and source in both dry and live output. | An enabled block that renders an empty value changes the cause from complete exclusion to rendered empty. Supplying visible content clears the finding. |
| A known document finding carries its location and fix in both human and data output. | Run ordinary or lifecycle composition and redirect the streams. The same warning can be reported alongside an independent reference error. | Denying a warning changes whether the command succeeds or writes a document. Repairing the document clears the warning in every format. |
| Each task occurrence has a separate verdict and healthy siblings remain checkable. | Move the same task into an external list, a catalog group, or a standalone task document. The report follows the value that supplied it. | Editing the active declaration clears that failure. Editing an overwritten value leaves it in place. An unreadable list explicitly leaves its child walk unchecked. |
| A dry run returns findings and available previews without launching, writing, or asking. A real run preserves its existing stop point. | Switch among the three Claudine commands or between human and JSON output. Compare an early root refusal with a late task failure. | A proven error or warning changes dry exit from 0 to 2. An approval required at launch leaves work unchecked. A live write can supply a value at the next task's turn. |

I used the workspace binaries with disposable files, separate captured streams, and a fixture provider that records launches. The first probes compared identical body and inline content, a referenced group leg, and ordinary and reference-stop `md compose` output. Each changed one value or construct to distinguish the expected outcome.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R21-F1 — Live sequence task failures omit why a Markdown prompt body is empty | .1–.7, .S1–.S8 | **verified fixed** | The task output and failure event keep the shared cause and the body edit. An independent probe placed a sole false block in a Markdown prompt reached through a group leg inside a referenced YAML sequence. Live named the leg, file, condition and line 6 at the task turn, exited 1 and launched nothing. JSON retained three enclosing trail frames. Changing the block to visible made the dry check clean and allowed one live launch. | The omission is repaired. R22-F1 concerns a separate classifier that overstates the cause with mixed content. |
| R21-F2 — The root prompt error recommends a Markdown body the task cannot use | .1–.2, .S1–.S8 | **verified fixed** | Both bodyless root formats use the string edit. Independently, a bodyless Markdown invocation with an external raw task list and a mapping at `prompt:` produced one refusal at `root.md:3:9`. Human dry run still previewed its independent sibling and live launched nothing. Removing the declaration exposed the expected no-executable error at the task's authored list entry. Using the suggested string cleared the dry errors and ran both tasks with a fixture provider that supplied the inline document edit. | All instances verified. |
| R21-F3 — Two dry-run CLI tests exceed the ten-second limit under load | .1–.2, .S1–.S10 | **verified fixed** | The four named replacements each run a single CLI invocation and preserve the original checks. Their concurrent times in this review were 1.296 s for the section preview, 1.160 s for the live section, 1.054 s for the loader text, and 1.112 s for the loader JSON. I cross-checked the archived 15,505-case full-run output and reran the adjoining body, report and fleet tests. | All instances verified. |

| Ledger children | Verification |
| --- | --- |
| R21-F1.1–.4 | The live task cases assert the absent body, whitespace, false block and empty expression messages, including the corresponding edits and zero launches. The no-body and nested conditions have separate success controls. [Live task tests](claudine/cli/tests/l1/sequence_live_empty_prompt.rs#L119) |
| R21-F1.5–.7 | The catalog fixture checks the failed leg alongside the sole healthy launch and preview. The loop and nested implicit body cases check the cause, authored line and remedy. The loop and implicit body also have live success controls. [Group, loop and nested body tests](claudine/cli/tests/l1/sequence_live_empty_prompt.rs#L119) |
| R21-F1.S1–.4 | The inline CLI cases retain the supplied property's remedy and prompt-relative line. The chained direct control retains its own body cause. The first live task case checks the root failure event's unchanged `composition.failed` code, the augmented message, and the absent blocked marker. [Inline cases](claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs) · [Failure event assertion](claudine/cli/tests/l1/sequence_live_empty_prompt.rs#L119) |
| R21-F1.S5–.8 | The late root body cases run the earlier writer, verify the false condition fails at task two without a second launch, and check two launches when the writer supplies true. The handoff names the target, and the invocation preflight control names its own line before launch. Dry records keep the two-frame occurrence, source file, condition and hint in the nested and catalog controls. The independent three-frame probe crosses the same composition and compact failure boundaries. [Late root and handoff tests](claudine/cli/tests/l1/sequence_live_empty_prompt.rs#L227) · [Dry context tests](claudine/cli/tests/l1/sequence_live_empty_prompt.rs#L172) |
| R21-F2.1–.2, .S1–.2 | The located dry and live refusals give the same string edit for YAML null and bodyless Markdown array. Omission retains the expected bodyless failure. The valid string supplies usable text. A formal YML explicit sibling previews while the root is refused. With omission, that sibling and the separate Markdown prose control each preview. [Declaration controls](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs#L87) |
| R21-F2.S3–.4, .S7–.8 | Direct inline checks retain null and array guidance, setter-on-omission, mismatch precedence, and the independent schema and section defects. The root optional schema cannot erase the authored refusal. Live still reports one located refusal and its finalize handler receives the existing code. Chained direct compose and referenced prompt and nested body controls keep their separate null and omission rules. [Direct and referenced cases](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs) |
| R21-F2.S5–.6 | Both sequence guides qualify omission and show the valid string form. The DMLS path projects a validator type mismatch and its own optional hint. It never calls Claudine's private report projection or recommends an invocation body. [Sequence guide](claudine/docs/cli/sequence.md) · [Registered string constraint](claudine/registration/composition.yaml) · [Editor diagnostics](darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs) |
| R21-F3.1–.2 | The split section cases assert exact preview or launch text. The split loader cases assert four physical locations, exit 2 and no command marker. The human case verifies the healthy tail. The declared Level 1 target compiled and ran all four. [Section cases](claudine/cli/tests/l1/dry_run_body_source.rs#L258) · [Loader cases](claudine/cli/tests/l1/dry_run_check.rs#L387) |
| R21-F3.S1–.6 | The four no-write and first-run controls retain their fixture assertions. The full body-source and report modules ran in the six-worker selection. I checked their names and durations in both the current run and the prior repair's full run. [Passivity controls](claudine/cli/tests/l1/dry_run_check.rs) |
| R21-F3.S7–.10 | Missing prompt and malformed task have separately scheduled diagnostic and live assertions. I checked the earlier root-source, provider, empty-agent, transclusion, and exclusive-executable passes in the full-run output. The current selection includes the fleet roster guard, per-fleet graph tests and the affected report modules. [Earlier timing cases](./review-20.md#finding-ledger) · [Affected report cases](claudine/cli/tests/l1/dry_run_check.rs#L1460) |

I checked the previous finding inventories and repair dispositions through review 21. No earlier finding or human ruling remains open. [Review 21 repair ledger](./review-21.md#finding-ledger)

## Unblocked Findings

### R22-F1 — Empty prompt diagnostics attribute mixed content to excluded blocks

**Authority (spec).** The empty-body check distinguishes “all contributing blocks excluded” from “an empty rendered result with no proven cause.” The message standard requires “The cause that actually applies” and says to “render only the cause that applies.” [Checks](./spec.md#checks) · [Message standard](./spec.md#the-error-message-standard)

The defect class is treating one observed exclusion as proof of the cause of the entire empty result. Before probing, I expected the two-block prompt below to report that it rendered to nothing and to point the author toward the inputs its body reads. I expected that giving `blank` visible text, or replacing its interpolation with literal text, would clear the diagnostic while `review` stays false. Keeping only the first block should retain the specific false-condition explanation.

```markdown
---
agent: goose
review: false
blank: ''
---
::block when="review"
Review the patch.
::end-block
::block when="true"
{{ blank }}
::end-block
```

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R22-F1.1 | Claudine direct chained composition | Save the fixture as `prompt.md`. Run `claudine compose prompt.md` live and with `--dry-run --json`. | Dry exit 2 and live exit 1 both say every block was left out and list only `review` at line 6. No provider launched. | Keep the error and say that the body rendered to nothing. Offer an input check that also applies to the enabled block. |
| R22-F1.2 | Claudine direct inline composition and an inline sequence task | Indent the same body under `prompt: |` in `inline.md` and reference it from the sequence's explicit task. | Direct and sequence dry JSON both point to the `prompt:` value and claim every block's condition was false. Both live messages repeat the claim. No provider launched. | Keep the inline value location and relevant prompt edit. Use the rendered-empty explanation when complete exclusion is unproven. |
| R22-F1.3 | Claudine chained task and invocation body | Reference `prompt.md` from a group leg inside a YAML sequence. Separately move the expression outside the false block, first in the referenced prompt, then in a Markdown invocation with an implicit body task. | The group and root routes report the false block as the answer for the whole prompt. The group still fails at its task turn and the root still refuses at preflight. With visible text in the enabled block, dry exit is 0 and the group launches once live. | Preserve task identity and stop points. Identify the empty result without attributing all content to the false condition. |
| R22-F1.4 | Claudine includes and sections | Move `{{ blank }}` into `content.md` and read it through `::file`, `prologue:`, or `epilogue:` beside the false block. | Dry JSON attributes each empty prompt to the false root block. Replacing the section's text with visible content clears the error for both section routes. | The fact that a root block was excluded does not settle the cause of emptiness for the included or section content. Use rendered empty when other authored content contributes no output. |
| R22-F1.5 | Darkmatter ordinary composition | Run `md compose prompt.md` with human and JSON output. Add an `initialize` info event to use the lifecycle route. | Both routes exit 0, warn that every block was left out, and attribute the JSON row to the false block. Making the first condition true restores visible output and removes the warning. | Keep warning severity and successful composition. Use rendered empty and a file-level position when there is no proven culprit. |
| R22-F1.6 | Darkmatter prospective body check after a reference stop | Replace the first block's prose with `::file ./missing.md`. Keep the second block and repeat with the ordinary and lifecycle commands. | Both routes exit 1. The independent reference error is correctly located, but the body warning in both formats again claims that every block was excluded. With only the first block present, the same explanation is correct. | Keep the reference error and the independently proven empty-body warning. The warning must account for the enabled block having rendered no text. |
| R22-F1.S1 | Complete-exclusion and rendered-empty controls | Keep only the false block, then keep only the true block with the empty expression. | The former identifies the proven false condition and gives an applicable body edit. The latter reports rendered empty and suggests checking inputs. The sequence failure stays at the task's turn. | Keep both outcomes, including the false block's authored position when it accounts for the whole result. |
| R22-F1.S2 | Nested page blocks and bodies handled by the collection engine | Wrap the false block in an enabled outer block. Separately put a typed `::map` beside the false block and render `{{ blank }}` in its rows. | Both give a generic rendered-empty verdict with no blanket exclusion claim. Visible text inside the mapped body clears the verdict. These routes do not supply false top-level records to the classifier. | Keep the conservative rendered-empty result where complete exclusion was not established. |

Darkmatter's [`EmptyBodyCause::classify_composed`](darkmatter/lib/src/findings/mod.rs#L118) sees only final emptiness and a nonempty exclusion list. Its [page-block evaluator](darkmatter/lib/src/markdown/compose/page_blocks/engine.rs#L108) adds to that list as soon as a top-level condition fails, even when another block ran or prose outside the block survives that stage. Claudine's [canonical preparer](claudine/lib/src/composition/prepare.rs#L1327) uses the result for both inline and chained launches. The compact live text, full live block and dry report then render the same typed cause. Darkmatter independently calls the classifier for [ordinary and prospective composition](darkmatter/cli/src/commands/compose/combined.rs#L377). Its [collection evaluator](darkmatter/lib/src/markdown/compose/collection_blocks/engine.rs#L338) counts skipped blocks without putting them in the root exclusion list. DMLS and `md validate refs` do not compose the body and cannot make this determination. The latter still reports the valid section reference cleanly.

Use the existing rendered-empty cause until the evaluator can attest that the exclusions removed all contributing content. Keep the precise explanation for a body proven to consist only of excluded blocks. Use the same conservative decision in both Darkmatter calls and Claudine's canonical preparer. This needs no per-command syntax, second evaluation pass, or reconstruction of a full render trace. Verify the mixed case and the single-block control through the public composer and the existing CLI report paths.

### R22-F2 — The Darkmatter compose warning drops the empty body's location and fix

**Authority (spec).** The message standard requires “The file and position” when proven and “One concrete next step in the hint.” The ownership decision assigns “[g]rouped report rendering for terminal, plain, and data output” to Darkmatter's shared report. [Message standard](./spec.md#the-error-message-standard) · [Ownership](./spec.md#decisions)

The defect class is flattening an actionable warning to its headline when ordinary composition succeeds. For this probe I kept only the false block from R22-F1 in `notes.md` and added one frontmatter line, `rows: [check]`. Before comparing the outputs, I expected the human warning to deliver the known file, block position and remedy that the JSON row carries, while both formats exit 0 and write the empty result. Changing the condition to true should remove the warning and write its text.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R22-F2.1 | Ordinary `md compose` success | Run the one-block fixture on redirected streams, then add `--output json`. | Human stderr prints the headline and the condition's bare line number. It gives neither the document name nor a fix. JSON contains `notes.md:7:1` and the hint to supply the condition's inputs or add unconditional body content. Both exit 0. | The human warning includes that known source and edit. Keep the successful exit and document output. |
| R22-F2.2 | Lifecycle composition success | Add an `initialize` info action and run the same options. | The initializer runs. Human output still drops both fields, while JSON locates `notes.md:9:1` and carries the hint. Changing only the condition clears the warning and produces visible output on both paths. | Keep the lifecycle ordering and render the same source and edit. |
| R22-F2.3 | Success after an allowed missing transclusion | Put `::file ./missing.md` inside the false block and add `--allow missing-transclusions`. | Ordinary and lifecycle commands complete successfully and give the same incomplete human warning. | Keep the allowed reference policy and render the complete empty-body warning. |
| R22-F2.S1 | Structured output and combined reference-stop report | Use JSON on a successful run. Remove the allow flag for the missing-reference fixture and capture ordinary and lifecycle human reports. | The machine diagnostic keeps the location and edit. The two combined reference-stop reports also show both fields, and retain the independent reference error. | Keep the structured and combined output intact. |

The Darkmatter CLI's `report_compose_diagnostics` reduces the warning to `warning.message` and an optional reference failure line. Both ordinary compose and the lifecycle write path call it. Darkmatter already constructs a typed empty-body finding and the machine output keeps it. Render its known position and hint with the existing finding presentation. Keep the current fallback for warnings that have only text, the deduplication and the stream handling. The documented example should show the complete result. [Warning footer](darkmatter/cli/src/commands/compose.rs#L1218) · [Lifecycle write](darkmatter/cli/src/commands/compose/lifecycle.rs#L610) · [Finding builder](darkmatter/cli/src/commands/compose/combined.rs#L449) · [Current example](darkmatter/docs/cli/compose.md#validation-and-errors)

### R22-F3 — Denying the empty-body warning drops its location and fix

**Authority (spec).** Severity belongs to the finding, while `md compose` “keeps its reference recoveries, warning policy, and disabled operations.” The error-message standard requires a proven location and a concrete edit. [Blocking](./spec.md#blocking) · [Message standard](./spec.md#the-error-message-standard)

The defect class is omitting the authored source and edit when turning a warning into a policy stop. Starting with the same one-block fixture from R22-F2, I expected adding `--deny dm.compose.empty_body` to change successful composition to exit 1 with no document. I expected the warning's location and remedy to remain available, alongside the fact that the warning was denied. Changing the condition to true should let the denied invocation succeed.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R22-F3.1 | Darkmatter policy stop, ordinary and lifecycle compose | Add `--deny dm.compose.empty_body` to both variants of the one-block fixture. | Both human invocations exit 1 and emit no document. The blocking diagnostics block keeps the message and code, but drops the file and column and substitutes a general policy hint to fix the warning or narrow the denial. | Keep the policy explanation and the warning's severity identity, proven source and concrete edit. |
| R22-F3.S1 | Machine policy stop | Add `--output json` to the same ordinary and lifecycle invocations. | Both exit 1 with one warning. Its `source` and `hint` match those on the corresponding successful JSON run. | Keep the data shape and the single row. |
| R22-F3.S2 | Corrected body under the same policy | Change only `review: false` to `review: true` in each fixture. | Both variants exit 0 and write `Review this patch.` with no empty-body diagnostic. | Keep the denial scoped to actual findings. |

This path exits before the successful warning footer. Darkmatter's [`blocked_diagnostics_block`](darkmatter/lib/src/markdown/errors/blocks.rs#L254) reads only each warning's message and code. The [CLI's blocking check](darkmatter/cli/src/commands/compose.rs#L979) passes the entire warning to it on both routes. Include the available location and edit when rendering this typed warning, using the existing warning presentation where it fits. Preserve the generic policy footer and exit status. A paired Level 1 test can assert the human policy text and edit and then rerun with a visible body.

## Blocked Findings

None.

## Recurrence

R22-F2 and R22-F3 are new siblings of the human-output loss in [review 21's compact live finding](./review-21.md#r21-f1--live-sequence-task-failures-omit-why-a-markdown-prompt-body-is-empty). That repair checked Claudine's direct, task, preflight, lifecycle and dry outputs. It left two independent human consumers of the same empty-body finding unchecked, Darkmatter's success footer and its policy-stop block. The report above compares the ordinary and lifecycle commands through both consumers, with machine and combined-report controls.

R22-F1 traces to the unchanged classifier that supplies both packages. The review 21 repair now faithfully transmits its verdict in the compact live message. Its fixtures established the cause for single-mode examples and did not mix a false guard with an enabled empty interpolation. The same incorrect claim already occurs on the long-form and data routes, so this is a newly found sibling in the empty-body diagnosis sweep, not a partial repair of R21-F1.

## Input Robustness Matrix

This repair changes the display of existing verdicts and splits test cases. The sequence source readers and field admission rules carry forward from the earlier review. Invalid syntax or a refused shape reports the proven source, excludes the refused work, and continues through independent siblings with identifiable boundaries. The public coverage is organized by decision below. [Prior loader matrix](./review-21.md#input-robustness-matrix)

| Decision | Admitted shapes and public evidence |
| --- | --- |
| YAML and Markdown frontmatter | Block and flow forms and implicit null remain supported. The CLI recovery cases reject duplicate YAML and Markdown names, record their respective document coordinates, and still preview the healthy tail. The graph cases cover trailing syntax and a second YAML document. |
| JSON and JSON5 | Both use the JSON5 loader, admitting comments and trailing commas and refusing duplicate keys or trailing non-document content. The CLI asserts the trailing-content coordinate and the graph exercises the shared loader. |
| JSONL and NDJSON | Blank lines are permitted and count toward physical row location. The recovering CLI reads the later malformed record as line 3, and the graph exercises both extensions. |
| Sequence, task and overlay fields | Graph checks distinguish omission, null, wrong whole-field type, mixed and all-invalid list contents, and explicit empty lists and overlays. Raw task rows keep their supported shorthand. |
| Authored prompt declaration | Required string routes refuse explicit null and a non-string before structured cleanup. Direct inline omission can use a caller setter, and chained and graph-selected body rules keep their null and omission cases. Empty and whitespace string values reach the content check. The independent external-list probe checks a mapping refusal and the one-edit string control. |

The sequence source loader checks duplicate keys and parses the admitted document before projecting it. The task and declaration validators inspect the authored values before defaults or optional validation can erase their shape. I checked the affected admission sites for load-bearing serde defaults, `Option` conflating explicit null with absence, filtered invalid elements, and ignored parse errors. The report changes under review introduce none of those reads. [Source loaders](claudine/lib/src/composition/sequence/data.rs) · [Public graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Declaration tests](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs)

## Verification

| User-visible requirement | Appropriate level and evidence |
| --- | --- |
| Dry-run streams, exits, ordered findings, skipped checks and unaffected previews | Level 1 CLI and public graph. The focused Claudine run covers root, child, invocation and file failures, both report forms, and the restored fixture controls. The independent external-list and nested group probes check identity and passivity. |
| Passivity and approval boundary | Level 1 loopback and marker checks cover read policies, command-backed sources and lifecycle effects. Level 2 detached tmux shows live shell denial and verifies that the dry run completes without asking or dispatching. |
| Existing real-run boundary and lifecycle identity | Level 1 preflight and task-turn tests verify first failure identity, failure events, late state, and healthy launches. The independent nested group probe and the root declaration probe exercised late and early refusal with a marked provider. |
| Shared diagnostic record, editor parity and legacy reference output | Level 1 Darkmatter CLI, public graph and DMLS. The schema-key parity checks cover typed codes, hints, and UTF-8 and UTF-16 positions. The legacy reference tests check text and JSON separately. The three findings describe the outstanding empty-body record or human-rendering defects. |
| Real-terminal report rendering | Level 2 detached tmux verifies the Claudine approval and status blocks, and the Darkmatter reference report's styling, stream and plain-output behavior. The spec has no physical keyboard-input requirement. |

The focused `just test` selections passed 1,069 Claudine tests and 129 Darkmatter and editor tests. Both used six nextest threads and recorded zero cases at or above 5 s. The Claudine repair's archived full run also shows 15,505 passing tests and no slow cases. The `just test-l2` selections passed three Claudine and two Darkmatter cases with detached tmux execution proof. These existing cases cover the listed contracts. The independent probes exposed the three gaps recorded above.

## Implementation Record Correction

I corrected the Phase 4 record's claim that the empty-body cause goes only as far as the composer proved. Its dated note records the mixed-content reproduction and both controls. [Implementation log](./implementation-log.md#2026-11-29-review-22-correction)

## Repair

> **started at:** 2026-11-29T11:33:41+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R22-F1 | The empty-body check treats an observed exclusion as proof that exclusions account for the entire rendered result. | **fixed** | A false block beside an enabled block containing a blank interpolation reproduced the false attribution. Removing the enabled block retained precise exclusion, and visible text cleared the warning. Both structural traversals now require every top-level region to be excluded and the authored gaps to be blank. The same report-backed classifier also accounts for document sections across all three consumers. |
| R22-F1.1 | Claudine direct chained live and dry output report rendered empty with an input hint and zero launches. | **fixed** | Direct chained live and dry JSON regressions assert rendered empty, an input hint, file-level attribution, and zero launches. |
| R22-F1.2 | Direct inline and inline sequence tasks preserve the authored prompt location and relevant edit in live and dry output. | **fixed** | Direct and sequence inline regressions assert the generic cause with the prompt value at line 5, column 9 in live and dry output. The sole-false inline control retains its prompt-relative condition line. |
| R22-F1.3 | Chained group legs and invocation bodies preserve the task identity and refusal boundary when other content renders empty. | **fixed** | Group-leg live and dry regressions assert the leg identity and task-turn failure. The invocation-body case refuses in preflight. Setting a visible value clears the group finding and launches exactly once. |
| R22-F1.4 | Transclusions, prologues, and epilogues participate in the cause check even if their content renders empty. | **fixed** | Claudine section and inclusion regressions assert generic emptiness for a blank transclusion, prologue, and epilogue. Composer tests also cover inline sections and visible section controls. |
| R22-F1.5 | Ordinary and lifecycle Darkmatter composition report a warning with file-level attribution for the mixed body. | **fixed** | Ordinary and lifecycle human and JSON runs preserve exit 0 and warning severity. JSON names the file with null line and column. Independent workspace CLI probes checked mixed, sole-exclusion, and visible outcomes. The existing unknown-interpolation regression now asserts file-only attribution while pinning its other warnings. |
| R22-F1.6 | Both prospective Darkmatter paths retain the independent reference stop and use the mixed-body verdict without blaming the false block. | **fixed** | Ordinary and lifecycle reference-stop regressions assert exit 1, the independent authored missing-file finding, and a generic prospective warning with no block attribution. |
| R22-F1.S1 | A sole excluded block retains its precise source and edit. An enabled empty interpolation reports rendered empty. Visible content clears the diagnostic. | **clean** | Sole-false, enabled-blank, and visible controls prove distinct outcomes. The independent CLI check returned one positioned warning, one file-level warning, and zero warnings for visible content. |
| R22-F1.S2 | An enabled outer block or an empty map alongside an exclusion produces a generic cause. Visible mapped content clears the diagnostic. | **clean** | Composer regressions prove nested exclusion and empty maps produce rendered empty. Visible mapped text clears the diagnosis. |
| R22-F1.S3 | Claudine compact live task and long-form/check projections carry the same cause without changing lifecycle error identity. | **fixed** | Focused live task, status-block, and dry output tests preserve the shared cause and editing hint. The group failure hook keeps its existing composition.failed identity. |
| R22-F1.S4 | The unified collection traversal may prove a sole false outer block even when its excluded contents contain a collection. | **fixed** | With a map inside the sole false outer block, the unified traversal proves complete exclusion and preserves the outer opener position. |
| R22-F1.S5 | Prose erased by an earlier replacement does not make a false block the only cause of emptiness. | **fixed** | The authored-body projection checks gaps before replacement. Tests distinguish erased prose outside a false block from a replacement contained within it. |
| R22-F1.S6 | Child exclusion evidence stays local across uncached and cached inclusions. | **clean** | Cache-off and cache-hit cases each assert the parent rendered empty with one root exclusion. The same fixture proves that the child composed directly has a precise excluded-block cause at line 4, column 1. |
| R22-F1.S7 | A sole excluded block carries its proven authored opener column. Bodies without an authored file position keep file-only attribution where available. | **fixed** | Named indented block tests assert column 3 in Darkmatter and Claudine. An unfiled body retains its body-relative line in the cause with no claimed file coordinates. |
| R22-F1.S8 | Prospective checks distinguish known false inclusion guards from unread reference targets. The former can still establish emptiness. The latter cannot. | **fixed** | The aggregate report distinguishes unread inclusions from known skips. The prospective regression reports generic emptiness for a false inclusion, and no empty-body warning for visible or unread controls. Reference stop ordering remains covered. |
| R22-F1.S9 | A passive section whose target is deferred leaves an empty result unchecked. | **fixed** | Public prologue and epilogue cases report the empty-body check as unchecked when command output supplies the target. A literal visible section leaves only the independent reference report. |
| R22-F1.S10 | Explicitly blank section text contributes no body content and preserves a complete-exclusion diagnosis. | **fixed** | Ten independent prologue and epilogue CLI probes cover empty lists, empty strings, whitespace, a named section rendering blank, and visible text. Evidence from before interpolation keeps a rendered-empty template distinct from an authored blank section. The full-suite failure on that distinction reproduced in isolation and passed after the correction. |
| R22-F2 | The successful human warning footer flattens an actionable finding to its headline. | **fixed** | The sole false block reproduced a headline without source or edit. Making the block visible removed the warning. Finding-backed warnings now use the shared location and hint formatter, and other warnings use their established human presentation. |
| R22-F2.1 | Ordinary human composition carries the proven document, location, and edit while still succeeding. | **fixed** | Ordinary composition exits 0 and writes the empty body. The warning contains the authored location and edit once. The visible control composes without the warning. |
| R22-F2.2 | Lifecycle success carries the same fields and keeps initializer ordering. | **fixed** | Lifecycle output shows initialization before the single warning, with the exact authored location and edit. The visible control succeeds without a warning. |
| R22-F2.3 | Allowed missing transclusions retain successful output and the full empty-body warning on both routes. | **fixed** | Ordinary and lifecycle runs using --allow missing-transclusions exit 0 and contain the warning and edit exactly once. The false block contributes no reference diagnostic. Independent CLI probes confirmed both routes. |
| R22-F2.S1 | Successful JSON and both combined reference-stop reports carry the source and edit once, retaining independent reference errors. | **clean** | Successful JSON contains the original typed warning once, with the known source and hint. Both combined stops keep the reference error and the empty-body warning with its edit. |
| R22-F2.S2 | Earlier Claudine compact-live, long-form, and dry consumers preserve the source and repair guidance. | **clean** | The Claudine focused run verified compact and long-form live refusal and dry output, including the source and edit for direct, inline, and sequence routes. |
| R22-F2.S3 | The separate early-failure footer only delivers skipped triggers and unsaved approvals. An empty-body warning uses its policy or combined-report path. | **clean** | The early-failure footer selects only invalid triggers and unsaved approvals. Invalid-trigger regression tests prove its failure path preserves one warning. Empty-body stops reach the policy or combined report. |
| R22-F2.S4 | The schema near-miss warning includes its authored position and one copy of its suggested edit. | **fixed** | Near-miss key advice prints doc.md:6:1 and the suggested spelling once. The typed JSON regression retains the same diagnostic fields. |
| R22-F2.S5 | The legacy and malformed structured link-title warnings include their authored positions, with one copy of the legacy cleanup edit. | **fixed** | Compose reports both structured link-title positions and the legacy md clean edit once. The document retains both links. |
| R22-F2.S6 | Call, member, trigger, and tolerated-reference warning producers retain their existing prose when it already carries the available source or remedy. | **clean** | Call, member, and invalid-trigger tests retained warning identities and tailored headlines. An allowed missing target on standard input preserved visible output and emitted one failure-class row. |
| R22-F2.S7 | Successful md render link-title warnings carry the proven column as well as the file and line for both structured title variants. | **fixed** | The md render regressions assert doc.md:5:1 and doc.md:7:6 once and both links in the deliverable. The path now uses the same finding markup as compose. |
| R22-F2.S8 | Body-call, lifecycle-call, and member warnings include their proven columns within their existing source text. | **fixed** | Body-call, lifecycle-call, and undeclared member tests each assert the independently established column once in their original headlines. |
| R22-F3 | The human policy-stop report drops authored evidence and editing guidance from a denied warning. | **fixed** | Denial previously showed only the warning headline and code. The policy block now reuses the same warning formatter as the success footer, with the code enabled and the existing policy explanation. A visible body succeeds under the same policy. |
| R22-F3.1 | Ordinary and lifecycle policy stops report the source and edit, warning code, and policy guidance while suppressing the document. | **fixed** | Ordinary and lifecycle deny cases both exit 1 with empty stdout, one warning code, the authored position and specific edit, and the generic policy explanation. The lifecycle initializer precedes the stop. |
| R22-F3.S1 | Machine policy stops return a single warning with the same source and hint as a successful JSON run. | **clean** | Four ordinary and lifecycle JSON cases independently assert one warning, its exact file, line, column, and hint, and the exit and document result for each policy. |
| R22-F3.S2 | A corrected body succeeds under the same denial policy in both ordinary and lifecycle composition. | **clean** | Changing only the guard to true lets the ordinary and lifecycle runs write visible body text under the same deny policy. Both produce zero empty-body warnings. |
| R22-F3.S3 | Other policy stops keep their existing warning identity and message presentation when the selected warning already presents its source or only has text. | **clean** | Member denial keeps the tailored message, exact source once, and code. Call, undeclared-property, invalid-trigger, and library runtime guard cases also passed. |
| R22-F3.S4 | A denied schema near-miss warning carries its authored position and suggested edit once. | **fixed** | Near-miss denial prints the warning code, doc.md:6:1, and suggested spelling once. It exits 1 with no written document. |
| R22-F3.S5 | Denied legacy and malformed structured link-title warnings on compose and render carry their positions, with one copy of the legacy cleanup edit. | **fixed** | Four compose and render denials independently select the expected legacy or malformed warning, with the exact position and no document. The legacy cleanup edit appears once. |

### Outcome

**Complete** in 1h 17m 48s.

Parent findings totaled 3 = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
The 33 instance and consumer rows include 23 fixed and 10 clean. No findings remain open.

| Area | Verification command | Result |
| --- | --- | --- |
| Darkmatter | `NEXTEST_TEST_THREADS=6 just test` | 18,655 passed, zero at or above five seconds |
| Claudine | `NEXTEST_TEST_THREADS=6 just test` | 15,519 passed, zero at or above five seconds |
| Darkmatter | `BISCUIT_TEST_REQUIRED_BACKENDS=tmux BISCUIT_L2_THREADS=3 just test-l2 level2_compose_refusal_styles_the_report_on_stderr_with_stdout_redirected level2_compose_refusal_stacks_at_the_width_of_stderrs_pane level2_no_color_request_keeps_the_reference_report_plain` | 3 passed with tmux execution proof |
| Claudine | `BISCUIT_TEST_REQUIRED_BACKENDS=tmux BISCUIT_L2_THREADS=3 just test-l2 level2_dry_run_asks_no_shell_approval_in_tmux level2_preflight_shell_denial_renders_status_block_in_tmux level2_composition_source_lookup_renders_status_block_in_tmux level2_report_status_styled_in_tmux` | 4 passed with tmux execution proof |
| Darkmatter and Claudine | `just lint` | Passed in both areas, including the Darkmatter Zed WASM check |
| Workspace root | `just check-tier-coverage claudine darkmatter` | Passed with zero stranded tests |
| Darkmatter | `just publish-skills` | Published use-darkmatter and use-dmls |
| Darkmatter and Claudine | `just build` | Passed in both areas |
| Workspace root | `git diff --check -- .claude/skills darkmatter claudine/README.md claudine/docs claudine/cli claudine/lib` | Passed |
