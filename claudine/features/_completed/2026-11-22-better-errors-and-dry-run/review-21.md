---
$schema: feature-review.yaml
ready: false
findings:
  - id: R21-F1
    priority: high
    description: Live sequence task failures omit why a Markdown prompt body is empty
    result: fixed
  - id: R21-F2
    priority: high
    description: The root prompt error recommends a Markdown body the task cannot use
    result: fixed
  - id: R21-F3
    priority: high
    description: Two dry-run CLI tests exceed the ten-second limit under load
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.2-sol
created: "2026-11-29T10:25:07+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-21.md
previous: 2026-11-22-better-errors-and-dry-run/review-20.md
next: 2026-11-22-better-errors-and-dry-run/review-22.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-29T10:42:16+00:00"
---

# Review 21 — Better errors and a diagnostic dry run

The four review 20 findings are verified fixed. Three new findings keep the feature from production readiness. A live task can omit why its Markdown prompt body is empty and how to fix it. An invalid root `prompt:` can recommend falling back to a Markdown body that the source cannot supply. Two Level 1 CLI tests also exceeded the hard timing limit in the review run.

## Observable promises

| What a caller should see | Changes that should preserve it | Changes that should alter it |
| --- | --- | --- |
| A failed prompt explains which checks were skipped and preserves the preview of healthy siblings. | Move a prompt into a standalone task or group and preserve its content and reference base. Human and JSON output still report the same errors and unchecked work. | Repairing the missing reference or parse error clears its linked rows. An explicit empty list stays clean. |
| An authored prompt declaration receives one verdict at the point where its command chooses a composition mode. | Move the task list from the invocation to a separate file. Use formal YAML or Markdown, and compare dry and live modes at the same boundary. | Removing an invalid root declaration allows body mode. A caller setter can fill an omitted direct inline prompt. An independent task stays available to dry run. |
| A report points to the authored value and preserves the task occurrence that used it. | Move tasks into selected data, into a template, or through a standalone task reference. The verdict follows the value. A repeated reference keeps each occurrence. | Editing the active value changes the finding. Editing an overwritten value leaves it in place. |
| An empty prompt explains the established cause and gives an edit to the input that supplied the text. | Move a prompt between a direct launch and a sequence task, or move the task into a group or nested sequence. A live task-turn failure stays at its task turn. | Fixing an inline prompt requires editing its value. Fixing a chained prompt requires changing its body or the inputs it reads. A true condition restores the content it selects. |
| A dry run returns findings and a preview without effects. Darkmatter preserves its existing recovery and severity policy. | Switch among the three Claudine commands or from a human report to JSON. Exercise Darkmatter's shared findings through `md compose`, `md validate refs`, and the editor where applicable. | Under network `ask`, content that requires approval remains unchecked. Under `deny`, it gets a refusal. An allowed loopback read can inform the preview. |

The public probes used the workspace binaries, disposable files, redirected streams, and a local provider stub with a launch marker. The test runs below cover the public graph and editor paths alongside the CLI.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R20-F1 — Sequence reports omit work that could not run | .1–.5, .S1–.S11 | **verified fixed** | A standalone task that references a separate group retained one missing-prompt error at `tasks/group.yaml:4:13`, two related unchecked rows for that child, and three healthy previews out of four tasks. Editing that one reference cleared the error and both rows. In a separate probe, one malformed prompt file used directly and through a task file gave one parse refusal and two linked rows per occurrence. Both neighboring prompts previewed, and a single edit cleared both occurrences. | All ledger instances verified. |
| R20-F2 — Dry run and live execution disagree on invalid inline prompt declarations | .1–.3, .S1–.S9 | **verified fixed** | A Markdown invocation with `prompt: null` and an external raw task list produced one `dm.schema.type_mismatch` at `root.md:3:9` and linked it to the implicit body preview. The explicit task remained independently checkable. Live refused before any provider launched. Removing the declaration admitted both steps in the dry run. The direct command and the sequence check use the authored declaration guard before optional schema cleanup. | The declaration verdict is verified. R21-F2 concerns the separate choice of remediation text for a correctly refused value. |
| R20-F3 — Sequence reports present execution paths as authored paths | .1–.4, .S1–.S20 | **verified fixed** | A selected JSON group replaced an unused group and supplied a leg through `work.yaml`. The missing prompt pointed to `work.yaml:2:9` with the trail `[0]`, `[0].incoming.tasks[0].task`, `prompt`. The human live report retained the selected address and task labels and stopped before launch. Editing only the standalone prompt reference cleared the finding. | All ledger instances verified. |
| R20-F4 — Empty inline prompts suggest editing the document body | .1–.3, .S1–.S8 | **verified fixed** | A standalone group leg's `with.prompt: ""` overrode its prompt document. Dry run named the supplying value at `work.yaml:4:11`, and the ordinary live report named the empty overlay and its remedy. Editing the overlay cleared the error. The authored, caller-supplied, and lifecycle-supplied cases kept their own remedies. | The inline repair is verified. R21-F1 is the chained Markdown sibling of the compact live message. |

The evidence below covers all 63 children in the previous ledger. I checked the earlier review inventory through iteration 19 and found no outstanding earlier finding or human ruling. [Review 20 repair ledger](./review-20.md#finding-ledger) · [Review 20 verification of the preceding findings](./review-20.md#previous-finding-verification)

| Ledger children | Independent verification and test evidence |
| --- | --- |
| R20-F1.1–.3, .S1, .S3–.4, .S9 | The CLI controls exercise known prompt roles, ambiguous or unread task definitions, inline and referenced containers, named catalog entries, and linked rows for unread child lists. The public graph verifies that a malformed child remains unadmitted and its healthy sibling is reachable. The standalone-task-to-group probe independently checked the child link, the neighboring previews, and the count of leaf tasks. [CLI status and occurrence tests](claudine/cli/tests/l1/dry_run_check.rs#L1264) · [Public graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L452) |
| R20-F1.4–.5, .S2, .S5–.6, .S11 | The root parse and empty-list controls distinguish a linked task-walk status from zero work. The missing-root, pending picker, command-backed refusal and generated-prompt cases keep the distinction between a proven blocker and a dependency deferred to launch. Direct and referenced shell refusals link their skipped command. The admitted referenced command and side effect each leave an info row and no marker. Live preflight keeps its typed stop and omits those passive rows. [CLI status and marker tests](claudine/cli/tests/l1/dry_run_check.rs#L1345) · [Source deferral tests](claudine/cli/tests/l1/dry_run_source_effects.rs) · [Live preflight tests](claudine/cli/tests/l1/sequence_preflight_baselines.rs) |
| R20-F1.S7–.8, .S10 | Direct and task-file groups keep nested body reads of `group` and implicit looping-prompt reads of the group operation deferred. A loop leg's explicit operation takes precedence through either route and composes cleanly. [Group scope and operation tests](claudine/cli/tests/l1/dry_run_check.rs#L1410) |
| R20-F2.1–.3, .S1, .S3–.4, .S6, .S8 | The paired CLI cases cover Markdown and formal YAML sequence roots, direct inline array, null and omission, and the different null rule for a referenced prompt or nested body. The inline-sequence mismatch takes precedence, including in the rendered snapshots. A valid string can still be dropped by an optional enum constraint. The caller setter fills omission while the authored type refusal survives an otherwise valid setter. [Declaration, precedence and schema tests](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs#L70) |
| R20-F2.S2, .S5, .S7, .S9 | The owner/child and one-row suites keep a single verdict per cause. An unrelated schema type error or missing section remains visible beside the declaration refusal. The independent explicit task still previews, and the live finalize handler receives the existing code. [Declaration tests](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs#L103) · [Report reconciliation tests](claudine/cli/tests/l1/dry_run_one_row_per_cause.rs) |
| R20-F3.1–.4, .S1–.3 | Direct, mapped, and repeated reference controls preserve the occurrence and distinguish the overwritten field from the supplier. Grammar and data advice use the authored leaf, and the launch timeout uses the authored row address alongside the incoming value position. The independent selected JSON case exercises nested selection, the external task file and the live human report together. [Authored source and live heading tests](claudine/cli/tests/l1/dry_run_authored_trails.rs#L61) · [Key occurrence tests](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs) |
| R20-F3.S4–.9, .S11–.14, .S18 | The root and nested template controls cover references, launch overlays, selection data, overlay grammar and a container list supplied by a template. Selected loop, lifecycle and declaration diagnostics keep their typed causes. The `with.agent` and `with.model` cases retain the supplying token, and the shell refusal links to its selected command. A computed list points to the expression without a fabricated child field. The graph check verifies the authored ancestor file as well as its property. [Authored supplier tests](claudine/cli/tests/l1/dry_run_authored_trails.rs#L184) · [Graph ancestry tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L858) |
| R20-F3.S10, .S15–.17, .S19–.20 | Launch conflicts retain the separate timeout and interactive suppliers. Provider and schema refusals identify the active overlay. The live controls distinguish raw-list and formal-list headings and retain the actual evaluation or empty-list cause for rejected agent or model hints, including a task agent rejected with a provider flag. [Launch supplier tests](claudine/cli/tests/l1/dry_run_authored_trails.rs#L270) · [Provider tests](claudine/cli/tests/l1/sequence_task_providers.rs#L636) · [Live preflight tests](claudine/cli/tests/l1/sequence_preflight_baselines.rs) |
| R20-F4.1–.3, .S1–.2, .S4, .S7–.8 | Direct and sequence inline cases distinguish absent rendered content, whitespace and proven false conditions. The inline block uses a prompt-relative line. Chained dry run keeps the file line and body remedy. The caller case points to its setter, the formal CRLF case locates the value at `3:9`, and an empty expression produces no claim about an excluded block. The live inline stop line keeps its typed empty cause. [Empty prompt tests](claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs#L82) · [Typed error tests](claudine/lib/src/composition/error/tests.rs#L3544) |
| R20-F4.S3, .S5–.6 | An empty task overlay uses the evaluated `with.prompt` value. A lifecycle handoff names its own overlay. The compact live message for the authored inline reference and the task overlay each explains the inline cause and edit. The independent group-leg probe confirmed that those inline facts survive the group task result. The compact live chained cases are in R21-F1. [Overlay, handoff and inline launch tests](claudine/cli/tests/l1/dry_run_empty_inline_prompt.rs#L200) |

## Unblocked Findings

### R21-F1 — Live sequence task failures omit why a Markdown prompt body is empty

**Authority (spec).** The empty-composition inventory requires that Claudine render the established `EmptyBodyCause`, including an absent body, whitespace, or excluded blocks, and says “The hint follows the cause.” The message standard requires “The cause that actually applies” and “One concrete next step in the hint.” The live stop-point decision puts this error at the task's turn. [Inventory](./spec.md#inventory) · [Message standard](./spec.md#the-error-message-standard) · [Live stop points](./spec.md#a-real-run-uses-the-same-checks)

The defect class is loss of a known cause and its remedy when a typed composition failure becomes a compact task message. Before running the probes, I expected a false `review` condition to give the same specific explanation and body-edit hint whether the Markdown prompt was launched directly or reached by a sequence task. I expected changing only that condition to let the original task launch.

Start with this `child.md` and a root with `sequence: [{name: review, prompt: ./child.md}]` above a nonempty Markdown body. Use an installed provider or a local stub. Compare `claudine compose child.md`, `claudine sequence root.md --dry-run --json`, and `claudine sequence root.md`.

```markdown
---
agent: goose
review: false
---
::block when="review"
Review the patch.
::end-block
```

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R21-F1.1 | Top-level prompt task | Use frontmatter followed by no body at `child.md`. Add the prompt text as the control. | Dry run exits 2 with `has no body` and the hint to add prompt text after frontmatter. Live exits 1 after preflight with `composed prompt body is empty for …/child.md`, without the cause or hint. The corrected file gives dry exit 0 and a successful live launch. | At the existing live task turn, explain that the file has no body and give the body edit. |
| R21-F1.2 | Standalone task file | Move the prompt reference into `kind: task` and make its body whitespace-only. | Dry run distinguishes whitespace. Live exits 1 with the same generic path-only message as the task with no body. No provider launches. | Preserve the whitespace cause and tell the author to add prompt text after frontmatter. |
| R21-F1.3 | Referenced nested sequence | Put the task in `nested.md` and use the false `review` block in `child.md`. Change only the block's condition to `true`. | Dry run reports the false condition and its line, with an applicable edit. Live exits 1 after preflight with the generic empty-body message. The live failure names the prompt file while the enclosing step supplies the displayed context. Making the condition true clears the dry finding and launches the live task. | Retain the nested task's identity and the proven condition, with a remedy the author can apply to the prompt. |
| R21-F1.4 | Serial group leg | Set `max_parallel: 1`. The leg's body is `{{ blank }}` with an empty string in frontmatter. | Dry run says the body rendered to nothing and recommends checking the expression inputs. Live names the failed leg and prompt file but gives neither the reason nor the edit. No provider launches. | Say that the body rendered to nothing and suggest checking the expression inputs. |
| R21-F1.5 | Parallel group selected from a catalog | Select the named group from `groups.yaml`. One leg reads the false block and another has a healthy prompt. | Both dry run and live preserve the healthy leg's eligibility. Live launches that leg and exits 1 overall. The failed leg only contributes the generic empty-body message. | Preserve the failing leg's proven condition and remedy while keeping the healthy leg's result. |
| R21-F1.6 | Looping prompt task | Add a one-pass loop to the referenced Markdown prompt with the false block. | The dry run names the condition and hint. The compact live wrapper names the prompt and then repeats the generic empty-body message. It exits 1 without a launch. | Carry the established cause and edit through the loop's task failure. |
| R21-F1.7 | Implicit body of a referenced nested sequence | Put the false block into `nested.md` itself and give it a task with only a name. Flip only `review: false` to `true`. | Dry run locates the false condition at line 7 of the nested file. Live gives the generic empty-body message for `nested.md`. The one-edit control clears the dry error and launches the live task. | Retain the cause and remedy for the nested document's own body at the task's turn. |

The standard live `compose` block and the sequence invocation-body preflight report both displayed the false condition and body remedy. The latter already publishes the detailed error beside its compact stop line. Direct `inline-compose` and inline sequence tasks kept their inline remedies. Chained dry-run JSON distinguished all four proven causes tested above.

The Claudine library's [`empty_prompt_message`](claudine/lib/src/composition/error/empty_prompt.rs#L60) returns just the empty-body label and file on the chained branch. That is the text used by the CLI's [compact step status](claudine/cli/src/commands/wrap/sequence/iterate.rs#L829). The [loop task wrapper](claudine/cli/src/commands/wrap/sequence/task_run.rs#L631) carries the same text into its task failure. Direct and preflight reports use the existing cause-aware renderers. The smallest repair is to reuse Darkmatter's existing cause phrase and hint when projecting this chained failure for a live task, preserving the task occurrence and the typed failure, lifecycle routing, and stop point. A Level 1 paired CLI test can exercise a direct task and the looping wrapper with the same prompt and a one-edit control. [Darkmatter's cause and hint](darkmatter/lib/src/findings/mod.rs#L134) · [Claudine's full live renderer](claudine/lib/src/composition/error/render/provider.rs#L19)

### R21-F2 — The root prompt error recommends a Markdown body the task cannot use

**Authority (spec).** The error-message standard requires “One concrete next step in the hint.” The motivating YAML sequence and the check inventory establish that “a YAML file has no body.” [Message standard](./spec.md#the-error-message-standard) · [Checks](./spec.md#checks)

The defect class is offering an edit whose stated outcome is unavailable for the document and task being checked. I expected a malformed root `prompt:` to receive an edit that resolves the refusal and supplies the implicit task. For Markdown with a usable body, removing the malformed field can reach that body. For formal YAML or an empty Markdown sequence, a nonempty string is an edit that can supply the task.

```yaml
kind: sequence
agent: goose
prompt: null
sequence: [{name: review}]
```

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R21-F2.1 | Formal YAML invocation, dry run and live preflight | Save the fixture as `root.yaml` and run `claudine sequence root.yaml` with and without `--dry-run --json`. Remove only `prompt:` as one control and replace only its value with a nonempty string as the other. | Both verdicts point to `root.yaml:3:9` and recommend either a string or removal “to compose the Markdown body.” The removal gives dry exit 2 with `composition.no_executable` and “a YAML file has no body.” A nonempty string gives dry exit 0. Neither failing invocation launches a provider. | Recommend a string. A hint that offers removal must account for what the task would actually compose. |
| R21-F2.2 | Markdown invocation with no body | Keep the same implicit task, using `prompt: [review]` in a Markdown document that ends after its frontmatter. Remove only the declaration. | Dry run gives the same two-part hint. The removal gives dry exit 2 and says the task has no executable and the body is empty. | Recommend a string without implying the current document body can supply the task. |

The same formal loader handles `.yaml` and `.yml`. An explicit-task `root.yml` also gave the inaccurate Markdown-body explanation. Removing the invalid declaration cleared its dry-run error because the task loaded its own prompt. The Markdown control with populated prose passed after removal. Direct `inline-compose` gives a string-only hint, and chained `compose` takes the document body without consulting this root prompt guard.

Claudine CLI's [`Check::push_prompt_property_error`](claudine/cli/src/commands/document_check/mod.rs#L1303) chooses the hint from the command and subject. The dry check and live preflight call the same branch. The smallest repair is to recommend writing a nonempty `prompt:` string for a wrong-type root declaration. This works without predicting whether the chained body and sections would yield usable content. Keep the location, refusal precedence, and independent preview checks.

### R21-F3 — Two dry-run CLI tests exceed the ten-second limit under load

**Authority (defect).** The spec's exit-status and passivity tests use the area test recipe. The mandatory Level 1 timing criterion for this review counts a test of ten seconds or longer as failing even under host load. Both tests are part of the normal CLI Level 1 target. [Spec verification](./spec.md#exit-status-and-passivity) · [Repository test speed rule](.claude/skills/rust-testing/test-speed.md)

The defect class is cumulative CLI startup and composition work inside one Level 1 test that exceeds its budget when it competes with other work. I expected both tests' functional assertions and timing to pass through the package recipe. For each timed case I reran the same fixture and assertions alone, with only that test selected and one test thread. That control measures whether the case also exceeds the limit on its own.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R21-F3.1 | `dry_run_body_source::whole_yaml_list_preserves_an_invocation_section` | One test runs a dry preview and a live sequence using a formal YAML list and the invoking document's prologue. | **10.322 s** in the 2,315-case CLI run, **2.472 s** isolated, and **2.480 s** in the six-case rerun. The functional assertions passed. | Verify the preview and launch within the Level 1 time budget. |
| R21-F3.2 | `dry_run_check::a_document_that_fails_to_parse_fails_only_its_task` | One test runs the same recovering walk twice, in human and JSON modes, with malformed sources from four loader families and a healthy tail task. | **10.169 s** in the CLI run, **2.158 s** isolated, and **2.104 s** in the six-case rerun. The functional assertions passed. | Verify human output, structured locations, the healthy tail, and no command marker within the timing budget. |

The CLI selection used six test threads. A concurrent Darkmatter build and library verification overlapped its early cases. One-minute load reached 30.32 and then 23.77 on a 16-core host. The six isolated measurements ran with one-minute load falling from 5.31 to 4.43. The six-case rerun also used six threads and every case finished under five seconds. The specific shared bottleneck remains unmeasured.

Four single-invocation controls also exceeded five seconds during the loaded run and cleared on isolated remeasurement.

| Test under `dry_run_check` | Loaded selection | Isolated | Six-case rerun |
| --- | ---: | ---: | ---: |
| `a_dry_run_writes_nothing_anywhere::compose_yolo` | 7.214 s | 0.932 s | 0.908 s |
| `a_dry_run_writes_nothing_anywhere::inline_compose` | 6.231 s | 0.933 s | 0.961 s |
| `a_dry_run_creates_no_configuration` | 7.690 s | 1.431 s | 1.496 s |
| `a_dry_run_writes_nothing_anywhere::sequence` | 6.354 s | 1.157 s | 1.145 s |

The smallest repair is to give the dry and live section checks separate named tests and do the same for the human and JSON loader checks. Keep the existing fixtures and assertions. That gives nextest one CLI invocation to schedule per case. Measure the resulting cases alone and in their concurrent package selection. [Section route and paired helper](claudine/cli/tests/l1/dry_run_body_source.rs#L58) · [Loader report test](claudine/cli/tests/l1/dry_run_check.rs#L392)

## Blocked Findings

None.

## Recurrence

R21-F1 is a missed sibling of [review 20's empty-inline finding](./review-20.md#r20-f4--empty-inline-prompts-suggest-editing-the-document-body), especially its compact live instance R20-F4.S6. That repair checked the inline branch of the same live text projection and used a chained dry run as a control. It missed the chained branch of compact task output and the looping wrapper that embeds it. The current sweep exercises both, including standalone, nested, serial and parallel group results. [Review 15's actionable-guidance sweep](./review-15.md#r15-f1--sequence-diagnostics-recommend-edits-the-selected-task-rejects) addressed edits suggested for the wrong authoring site. The remaining issue here is the complete omission of the proven cause and edit from a compact chained failure.

R21-F2 is a new instance of [review 15's unusable-edit finding](./review-15.md#r15-f1--sequence-diagnostics-recommend-edits-the-selected-task-rejects). Review 20's declaration repair added the root hint alongside the corrected verdict. Its formal YAML and Markdown tests checked the refusal and the valid string fix. They missed what the same hint's removal option does when the only task must use the invocation body. The current sweep follows the edit in both formats and compares the independent explicit task and direct-inline controls. [Review 20 declaration finding](./review-20.md#r20-f2--dry-run-and-live-execution-disagree-on-invalid-inline-prompt-declarations)

R21-F3 is a missed sibling of [review 1's Level 1 timing finding](./review-1.md#r1-f9--native-windows-level-1-timings-exceed-the-review-limit). Its repair split tests that ran three or more CLI invocations and cleared the remaining pairs in its measured run. The two pairs identified here exceeded the hard limit when they shared the host with concurrent work. The earlier no-write routes retained their split structure and cleared this review's isolated timing check.

## Input Robustness Matrix

The previous repair changes admission and source reporting for loaded task data. Invalid document syntax or a refused field shape yields an error at the proven source and prevents the refused work from running. A recovering graph continues through independent siblings when it can establish their boundaries.

| Loader or validator | Admitted shapes and exceptions | Public evidence |
| --- | --- | --- |
| YAML data and Markdown frontmatter | Block and flow forms and extensionless YAML data are supported. Implicit YAML null is a null value. A second YAML document is refused with the file location when the parser offers no coordinate. | The graph and CLI distinguish valid input, duplicate keys, trailing syntax, and a second document. The independent prompt probe refused malformed frontmatter under two occurrences while both healthy neighbors previewed. [Loader cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L415) · [Located loader cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L783) |
| JSON and JSON5 data | Both extensions share a loader that admits JSON5 syntax, including comments and trailing commas. | The public graph rejects duplicates and trailing tokens with source evidence. Valid JSON and JSON5 controls load successfully. The independent selected JSON probe locates the active row and its task's referenced field. [Data loader](claudine/lib/src/composition/sequence/data.rs#L158) · [Public cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L791) |
| JSONL and NDJSON records | The shared reader skips blank lines and keeps physical line numbers. | The public graph rejects a duplicate key or malformed record after a blank line. Valid controls load and the selected-row CLI cases retain physical source lines. [Record cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L799) |
| Task, list, and container shape | An omitted root list is undefined. An empty list is an explicit zero-task plan. An empty overlay `with: {}` is valid. Raw selected rows admit their supported scalar shorthand. | The graph checks absent, null and wrong whole-list types, mixed and all-invalid elements, empty lists and overlays, malformed reference values, and recovered children at alternate entry points. Removed keys are checked by presence, including null. [Field-shape cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L273) |
| Prompt declaration | Chained compose and graph-selected child modes can use the body for an omitted or null value. An authored null at the sequence invocation root is refused. Direct inline-compose can fill omission from a caller setter. Empty and whitespace strings reach the content check. | Public CLI controls cover absence, null, wrong whole type, empty input, valid strings, and schema cleanup. R20-F2 records the independent external-list probe. An array supplied where a string is required is refused as a whole. R21-F2 covers a misleading remedy for a correct null or wrong-type verdict. [Declaration tests](claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs) |

I checked the loaders and validators for load-bearing serde defaults, `Option` presence conflation, and ignored parse errors or elements. These paths inspect authored values before choosing a shape or applying schema cleanup. The JSON-family paths reject duplicates before trusting projected data. The record reader's blank-line skip and the raw task shorthand are intentional exceptions covered at the public graph boundary.

## Verification

| User-visible requirement | Level and evidence |
| --- | --- |
| Aggregated findings, task order and occurrence, preview, usage boundaries, exit and stream separation | Level 1 CLI tests and independent probes. The invocation cases cover the retired shell flag, help, forwarded arguments, root and configuration failures, and matching JSON and human severity counts. |
| Typed authoring and reference findings, fixes, exact source evidence, and editor parity | Level 1 public graph, CLI and DMLS. The editor cases compare shared schema codes, messages, hints and positions, including CRLF and UTF-8 and UTF-16 ranges. |
| Passivity, network policy and dependent work | Level 1 marker, loopback, and live/dry cases. Level 2 detached tmux confirms that a live shell approval is visible and the same dry run completes without an approval prompt or dispatch. |
| Live preflight ordering, lifecycle identity, late failure boundaries and independent errors | Level 1 live preflight, lifecycle and task-turn suites. The chained prompt probes confirm that these failures still occur at the task's turn. R21-F1 records the compact report gap at that boundary. |
| Terminal rendering and Darkmatter compatibility | Level 2 detached tmux verifies an approval refusal, linked source and excerpt, plain report output and narrow-width stacking. Level 1 Darkmatter cases verify the legacy reference baselines and combined reporting. Independently, an excluded block with a missing `::file` gave both the reference and empty-body findings. Making its condition true removed the empty-body finding and retained the reference error. The spec has no physical keyboard input requirement. |

The broad Claudine CLI selection ran 2,315 cases. All assertions passed, and its timing gate is red on the two cases in R21-F3. The other four slow measurements cleared on isolated remeasurement under the loaded-host rule. A separate 120-case Claudine provider and lifecycle selection, the 536-case Claudine library selection, and the 182-case Darkmatter and DMLS selection each passed with zero slow tests. All three Claudine and both Darkmatter Level 2 cases passed with detached tmux proof. The first attempt at the broad CLI selection combined two nextest filters, which selected the full CLI tier. I stopped that run and used the recipe's narrowing setting for the reported results.

## Implementation Record Corrections

I corrected the outdated statement that some referenced tasks and unreadable containers omit skipped-work status. I also corrected the description of reference positions to account for the file that supplied the active value. The dated note records the independent probes and the relevant marker tests. [Implementation log](./implementation-log.md#2026-11-29-review-21-correction)

## Repair

> **started at:** 2026-11-29T10:42:16+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R21-F1 | A compact failure projection discards the proven cause of an empty prompt and the edit that can restore content. | fixed | The baseline L1 probe stopped at the task turn with only the path and empty-body label. The compact display now reads Darkmatter's cause phrase and hint, which the dry check also uses. The combined focused selections passed 63 cases with zero slow tests. |
| R21-F1.1 | Top-level chained prompt task with no body gives the body edit at the live task turn. | fixed | The task names the absent body and its edit, then exits 1 with zero launches. Adding prompt text gives exit 0 and exactly one launch. |
| R21-F1.2 | Standalone task with a whitespace-only chained prompt distinguishes whitespace and gives the body edit. | fixed | The compact failure identifies whitespace and asks for prompt text after frontmatter. The provider marker is absent. |
| R21-F1.3 | Referenced nested task retains its occurrence and false block condition, with an applicable prompt edit. | fixed | Live names the enclosing step and prompt and locates `review` at line 5. Dry JSON retains the exact enclosing and child trail frames. Flipping `review` gives one launch. |
| R21-F1.4 | Serial group leg explains an empty expression result and how to check its inputs. | fixed | The failed leg identifies the rendered-empty result and names the inputs to check. It makes no false-condition claim and leaves no launch marker. |
| R21-F1.5 | Parallel group catalog reports the failing leg and false block remedy and preserves the healthy leg's result. | fixed | Live reports the failed leg and the condition at line 5 and launches only the healthy leg. Dry JSON has one error with the group and leg trail, and the human preview is exactly the healthy prompt. |
| R21-F1.6 | Looping prompt task carries the chained condition and edit through the task failure. | fixed | The loop wrapper retains `review` at line 6 and the edit, with zero launches. Flipping the condition allows one pass. |
| R21-F1.7 | Implicit nested body task reports the proven condition and edit at the live task turn. | fixed | The compact report names `nested.md`, the line 7 condition and the edit. Dry JSON retains both trail frames, and toggling only `review` launches the task. |
| R21-F1.S1 | Compact inline task projection keeps the prompt-value remedy for authored and overlay input. | clean | Earlier inline live cases still name and give the remedy for the winning authored or overlay value. |
| R21-F1.S2 | Direct live compose retains its cause-aware body report. | clean | The control retained the false condition at line 5 and the body edit, with zero launches. |
| R21-F1.S3 | Direct inline-compose keeps its prompt-specific remedies and locations. | clean | The earlier direct-inline cases locate the authored property and use prompt-relative block coordinates and property edits. |
| R21-F1.S4 | Failure status, lifecycle routing, and provider launch boundaries retain the typed failure and task occurrence. | clean | The root failure event receives the existing `composition.failed` identity and the augmented `err.msg`. The blocked event does not fire. The corrected controls launch without recording failure. |
| R21-F1.S5 | A root body task that first empties after an earlier step runs reports its late condition and edit. | fixed | The writer launches and changes the value. Writing false makes the second step fail at its turn with the condition and edit. Writing true allows both steps to launch. |
| R21-F1.S6 | A chained lifecycle handoff to an empty target retains the target's cause and remedy. | fixed | The live wrapper names the handoff target, its false condition and the body edit. Neither prompt launches. |
| R21-F1.S7 | Invocation-body live preflight retains its cause-aware report. | clean | The root body control retained the false condition at line 6 and the body edit, with zero launches. |
| R21-F1.S8 | Chained dry run retains the body remedy, document location, and task identity. | clean | The earlier chained dry case and new nested and catalog JSON cases assert the prompt file, block line, cause and body edit. Nested and catalog trails retain both frames. |
| R21-F2 | A diagnostic recommends a fallback whose stated result cannot be reached by the checked source and task. | fixed | The baseline YAML test reported the incorrect removal advice at `root.yaml:3:9`. The shared projection now gives the concrete string edit used by direct inline dry run. This avoids predicting the result of composing a body or section. The 270-case focused run passed with zero slow tests. |
| R21-F2.1 | Formal YAML root with null declaration gives a usable string edit in dry and live modes. | fixed | Both modes report one refusal at `root.yaml:3:9` with the string edit and zero launches. Removal yields `composition.no_executable` with the YAML cause. The suggested string previews the requested prompt. |
| R21-F2.2 | Markdown root with wrong-type declaration and no body gives a usable string edit. | fixed | Both modes report one refusal at `root.md:3:9` and give the string edit. Removal yields `composition.no_executable` with the empty-body cause. The suggested string previews the requested prompt. |
| R21-F2.S1 | Formal YML with an independent explicit task gives a valid edit and keeps the independent preview. | fixed | The malformed `.yml` fixture reports the string edit and previews exactly the explicit task. Removing the declaration clears the error and preserves that preview. |
| R21-F2.S2 | Markdown with usable prose still composes that prose after removal, and receives a usable string edit when malformed. | fixed | The populated Markdown case receives the same string edit. The omission control previews exactly the original prose. |
| R21-F2.S3 | Direct inline-compose keeps its type guidance and caller omission control. | clean | Dry run keeps the string edit for null and array and allows the setter only for an omission. Live uses the typed requirement to supply a string. |
| R21-F2.S4 | The root declaration's ownership, location, refusal precedence, and independent check results survive dry and live projection. | clean | The optional-schema, inline mismatch, one-row, independent preview, and live finalize identity controls passed. Each live regression reports one located refusal and leaves the provider marker absent. |
| R21-F2.S5 | The sequence guide tells authors when removing an invalid invocation declaration can work. | fixed | The guide gives the string example, qualifies removal by a usable body or independent executable tasks, and explains that the existing optional schema drop is treated as omission. |
| R21-F2.S6 | The registered schema and editor present their own type verdict without assuming a fallback body. | clean | DMLS projects the `string(no-coerce)` validator's message and optional hint. The type-mismatch builder supplies no fallback advice and does not call the CLI mode guard. |
| R21-F2.S7 | Direct chained compose still uses its body when the root declaration is omitted or null. | clean | Both direct chained controls complete the dry check without a prompt type refusal. Chained compose does not select its mode with the root sequence guard. |
| R21-F2.S8 | Graph-selected child prompts continue to use their own declaration and schema. | clean | Referenced prompt and nested body controls preserve body mode for omission and null. Referenced arrays keep the located schema refusals. |
| R21-F3 | Cumulative CLI startup and composition in a single Level 1 case causes the case to exceed its timing budget under contention. | fixed | Each replacement case runs one CLI invocation and retains its original fixture. The two affected modules passed all 139 cases at six workers with zero slow tests. One-minute load was 2.97 before and 5.80 afterward. The four replacements remained below 1.4 s in the full eight-worker selection. |
| R21-F3.1 | Formal YAML invocation-section preview and launch retain coverage within the timing budget. | fixed | The preview asserts the exact prologue and zero launches. The live case asserts one launch with the exact prompt. The cases took 1.237 s and 1.129 s alone, 1.275 s and 1.230 s at six workers, and 1.324 s and 1.193 s in the full run. |
| R21-F3.2 | Human and JSON loader recovery retain error locations, healthy work, and passivity within the timing budget. | fixed | The human case asserts four located loader errors and the healthy tail. The JSON case asserts four exact structured locations and exit 2. Both assert no command marker. They took 1.098 s and 1.095 s alone, 1.084 s and 1.080 s at six workers, and 1.104 s and 1.079 s in the full run. |
| R21-F3.S1 | Compose YOLO no-write control still proves one passive invocation and clears the timing budget. | clean | The no-write and passivity checks passed in 0.907 s at six workers and 0.916 s in the full run. |
| R21-F3.S2 | Inline-compose no-write control still proves one passive invocation and clears the timing budget. | clean | The no-write and passivity checks passed in 0.923 s at six workers and 0.928 s in the full run. |
| R21-F3.S3 | No-configuration control still proves one passive invocation and clears the timing budget. | clean | The control verified that no configuration was created in 1.484 s at six workers and 1.531 s in the full run. |
| R21-F3.S4 | Sequence no-write control still proves one passive invocation and clears the timing budget. | clean | The no-write and passivity checks passed in 1.204 s at six workers and 1.189 s in the full run. |
| R21-F3.S5 | Sibling body-source routes retain their preview, launch, and refusal expectations within the budget. | clean | All 27 body-source cases selected by the six-worker run passed. The longest was 3.656 s. |
| R21-F3.S6 | Sibling report and passivity routes retain their human, JSON, and live expectations within the budget. | clean | All 112 report cases selected by the six-worker run passed. The longest was 3.643 s. The JSON YOLO no-write control took 1.170 s. |
| R21-F3.S7 | The earlier missing-prompt diagnostic and live stop retain separate timing and assertions. | clean | The diagnostic and live stop took 2.084 s and 1.041 s, and the independent correction remains covered. |
| R21-F3.S8 | The earlier malformed task YAML diagnostic and live stop retain separate timing and assertions. | clean | The diagnostic and live stop took 2.208 s and 1.124 s, and the independent correction remains covered. |
| R21-F3.S9 | Earlier root-source, provider, empty-agent, transclusion, and exclusive-executable timing cases retain their split coverage. | clean | The earlier cases present in the affected modules passed the six-worker selection under 5 s with their existing success and refusal assertions. |
| R21-F3.S10 | The fleet roster guard and per-fleet graph tests keep their independent coverage and timing. | clean | All 23 cases passed in the focused fleet selection, including the roster guard, with a maximum of 1.069 s. |

### Outcome

**Complete** in 40 min 20 s.

The 3 parent findings reconcile as 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. The 37 instance rows reconcile as 16 fixed and 21 clean. No finding or instance IDs remain open.

- In `claudine/`, `NEXTEST_TEST_THREADS=8 just test --status-level pass --final-status-level slow` passed all 15,505 selected Level 1 tests in 22 min 33 s, with 16 filtered out and zero at or above 5 s. Nextest and its JUnit report recorded zero failures. The outer logging wrapper hit zsh's reserved `status` variable after the recipe finished.
- In `claudine/`, `just build` and `just lint` passed.
- `just check-tier-coverage claudine` reported zero stranded tests.
- In `claudine/`, `BISCUIT_TEST_REQUIRED_BACKENDS=tmux BISCUIT_L2_THREADS=4 just test-l2 level2_dry_run_asks_no_shell_approval_in_tmux level2_preflight_shell_denial_renders_status_block_in_tmux level2_report_status_styled_in_tmux` passed all three selected Level 2 tests with detached tmux execution proof.
- `git diff --check` passed. `md get` read back all repair metadata.
