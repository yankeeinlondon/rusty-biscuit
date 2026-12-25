---
$schema: feature-review.yaml
ready: false
findings:
  - id: R20-F1
    priority: high
    description: Sequence reports omit work that could not run
    result: fixed
  - id: R20-F2
    priority: high
    description: Dry run and live execution disagree on invalid inline prompt declarations
    result: fixed
  - id: R20-F3
    priority: high
    description: Sequence reports present execution paths as authored paths
    result: fixed
  - id: R20-F4
    priority: high
    description: Empty inline prompts suggest editing the document body
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-29T07:26:01+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-20.md
previous: 2026-11-22-better-errors-and-dry-run/review-19.md
next: 2026-11-22-better-errors-and-dry-run/review-21.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-29T07:41:11+00:00"
---

# Review 20 — Better errors and a diagnostic dry run

Review 19's key-verdict repair is verified. Four findings keep the feature from production readiness. A root sequence with `prompt: null` can pass dry run and fail live before its first task. Three other defects affect whether an author can identify what was skipped, locate the authored field, and apply the suggested fix. Each repair fits existing decisions.

## Observable promises

| Promise | Changes that preserve it | Change that should alter the result |
| --- | --- | --- |
| One report gives all independently established findings at the right task occurrence. | Inline tasks, formal references and selected rows carrying the same effective task give the same verdict. A repeated reference gets one finding per occurrence. Human and JSON dry run agree on severity and exit status. | Correcting the active key clears its finding. Correcting an overwritten key leaves the finding intact. |
| A report identifies the field that supplied the value and offers an edit the author can use. | Moving a task to a data file changes its authored address. Its verdict and cause follow it. A live failure report shares the source evidence and retains the original typed stop. | A template reading either spelling can make a rename unsafe. Fixing an actual blocker clears the related unchecked rows. |
| A dry run checks available work and describes unavailable work without effects. | `compose`, `inline-compose` and `sequence` share passivity. Moving a prompt or command into a standalone task preserves what can be checked at that occurrence. | Missing input or a denied read changes the dependent verdict. A proven empty plan stays clean. |
| The mode that will execute determines launch and preview diagnostics. | An inline prompt read directly, from a sequence root, or from a referenced prompt document retains the shape and content rules of its live route. | Changing the active prompt fixes an empty inline prompt. Editing the outside body affects chained composition. |
| Darkmatter's reference recovery and warning policy survive combined reporting. | Plain and JSON reports preserve reference behavior. A condition-blind reference check still finds the missing file in an excluded block. | With a proven false condition, an independent empty-body finding appears. Making that condition true withdraws the empty verdict while the missing reference remains. |

I compared these routes through the workspace CLI in disposable directories with a local provider launch marker. I also exercised the public sequence check and the editor's schema diagnostics through their existing test targets.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R19-F1 — Selected-row operators hide schema findings on intact child keys | R19-F1.1–.8 and R19-F1.S1–.9 | **verified fixed** | The direct, moved, and identity-mapped controls produced one `dm.schema.near_miss_key` at the active sequence child's `wth` and one `dm.schema.unknown_key` at a closed group leg's `wth`. Both roles produced one removal for `setup: null`, and the live mapped leg stopped with its typed removal cause and zero launches. Corrected keys cleared the reports. The missing-reference control still located the CRLF, non-ASCII input at `rows:2:70` with a correction. The cases below cover operator dependencies, ownership, and reconciliation. | None of the ledger instances remain open. R20-F3 concerns the separate reference, parser, and selection publishers that still put execution addresses in report text or structured trails. |

All children in the [review 19 ledger](./review-19.md#finding-ledger) were included.

| Ledger children | Evidence |
| --- | --- |
| .1–.6 | Direct and selected YAML controls agreed on the number and severity of findings, including identity maps for both container roles. The corrected `with: {}` and removal controls exited 0. The closed-leg refusal and ordinary missing reference retained their distinct codes and positions. |
| .7–.8, .S4, .S7–.8 | `name(alias)`, bare and `fm`-qualified templates, string and signed indexes, and computed indexes reading a sibling all retained advice. Reads of the typo, the replacement, or their containing objects suppressed it. Editing a required typo read alone produced the expected empty generated-name error. `template(when \|\| alias)` left the unrelated rename available. A consumed `with` operand blocked the rename, and an unrelated operand allowed it. Simplified Schema's public validation test returned the exact candidate alongside the existing hint. |
| .S1–.2, .S5–.6 | The selected-key tests passed for the unrelated-map case, literal offset names containing brackets and numeric strings, consumed and generated keys, and the earlier reference, parser, selection, and overlay location cases. Independently, a JSON list under `release.batches` was reached from two named Markdown tasks, with `wth` in both the incoming and overwritten lists. The baseline and overwritten-only edit each emitted two warnings at `records.json:17:13`, one under each occurrence, with the authored leaf `release.batches[0].incoming[0].wth`. The incoming-only edit emitted none. Mapped Markdown, YAML, JSON, JSON5, JSONL, and NDJSON controls each located the same child key in their own source. |
| .S3, .S9 | A mapped group with a removal on one leg and a missing prompt on another produced one error per leg. Correcting either left only the other, and correcting both cleared the report. The occurrence tests cover the group-level `execution` refusal, which my CLI probe also located once at `rows:3:5`. Direct and mapped group legs with two unknown keys retained both names in one schema finding. An independent live mapped leg reproduced one report error and the original typed stop cause. |

I found no earlier open finding or human ruling in the review history. The three review 18 parent findings remain closed at the scope verified in [review 19](./review-19.md#previous-finding-verification).

## Unblocked Findings

### R20-F1 — Sequence reports omit work that could not run

**Authority (spec).** The collector says that “Not checked findings replace silence” and that an unreadable prompt leaves one row per skipped provider and input check, with a link to the blocker when its location is known. The walk also promises to mark the task walk unchecked after a root parse failure. The passivity table says shell and side-effect tasks are described without dispatching them. [The collector](./spec.md#the-collector) · [What the check pass walks](./spec.md#what-the-check-pass-walks) · [What runs and what does not](./spec.md#what-runs-and-what-does-not)

The defect class is a report branch that returns after a failure or a resolved task reference without describing the checks or actions that could not run. I expected the status to follow the work the step reaches. Moving a known prompt, shell command or action into a `kind: task` file should preserve its status. If the referenced executable or children cannot be determined, the report can say that the task or its children were unchecked. It has no basis to claim a specific provider check for a completely unreadable task file.

I started with a three-step sequence, each step composing an existing prompt. For the middle step I used a missing prompt directly, then moved that same `prompt:` value into `task.yaml` and made the middle step reference the task. The direct route showed both unchecked rows linked to the missing prompt. The second reported the same missing prompt at `task.yaml:2:9`, then left the unchecked rows out. Correcting the one path removed the error and the neighboring steps remained checkable throughout.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R20-F1.1 | Standalone prompt task | `task: ./task.yaml` reaches `kind: task` and `prompt: ./missing.md`. Compare direct `prompt:` and change the reference to `./ok.md`. | Direct gives provider and input rows linked to the error. The task file gives the located error alone, exit 2. Both corrected routes exit 0. | Under the same task occurrence, carry the two unchecked checks and their link through the task-file reference. |
| R20-F1.2 | Unavailable task definition | Omit `task.yaml`, then supply a valid copy. Also try a loaded prompt task refused on `with: 3` or a closed-key error. | The missing file and grammar refusals each have an error and no unchecked row. A valid copy clears the failure. | Mark the known dependent work unchecked. Use a task-level status when its executable is unknown and finer checks when it is proven. |
| R20-F1.3 | Unavailable container children | Compare missing `group:` and `sequence:` files, a missing group catalog or entry, inline and referenced groups with scalar `tasks:`, and a task file whose terminal executable references a missing group or sequence. | Each gives a located refusal and no child-check status. A loaded formal sequence with `sequence: null` does give the linked `not checked: tasks` row. Changing the reference, entry, or list to a valid one clears the error. | One linked indication that the unavailable children could not be checked. Keep independently reached siblings. |
| R20-F1.4 | Root document load | Leave an open `[` in root frontmatter, then close it to make `sequence: []`. | The malformed root yields one located YAML parse error and no task-walk row. The corrected empty plan exits 0. A parsed root with `sequence: null` already links the unchecked walk to its shape error. | Report the linked unchecked walk after a root parse refusal too. |
| R20-F1.5 | Passive command and action descriptions | Move a `shell: touch task-marker` or `side_effect: {append_line: [effect-marker, a]}` from the sequence into a valid standalone task file. | Both direct shapes report an info row for the skipped command or action, exit 0. Both task-file shapes exit 0 with no row. No run created either marker. | Describe the same skipped work under the task-file occurrence. |

Direct prompt load, directly authored group legs, loaded referenced group and sequence children, and the mapped prompt control all retained their correct links. An explicit empty list stays clean. A command-backed root list reports a deferral. Live refusal probes exited 1 before launch and kept the typed stop cause. The preflight failure renderer intentionally leaves out passive info rows, so that live behavior is clean.

In Claudine, [`check_task`](claudine/cli/src/commands/document_check/tasks.rs#L928) branches on the outer executable and marks a container unread only on a particular list-shape error. The public walk already records the terminal executable when a task file revealed it. Use that information, plus whether the walk actually reached the child list, for the skipped status. Attach the existing finding ID when a proven refusal is available. The root parser return also needs a task-walk row in sequence mode. A shell or side effect still stays passive. [Terminal task metadata](claudine/lib/src/composition/sequence/preflight/check.rs#L712) · [Root load return](claudine/cli/src/commands/document_check/mod.rs#L859)

### R20-F2 — Dry run and live execution disagree on invalid inline prompt declarations

**Authority (spec).** Dry runs use the applicable command's input rules. An error is “a proven failure for the invocation being rehearsed.” The collector deduplicates equivalent findings at the same authored location and cause, and the message standard requires where and how to fix it. [Other commands](./spec.md#other-commands) · [Severity](./spec.md#severity) · [The collector](./spec.md#the-collector) · [Error-message standard](./spec.md#the-error-message-standard)

The defect class is applying different prompt-declaration rules to mode selection, value preparation, and report publication. I expected the same authored value to keep the same verdict when the live command decides the mode from it, and the report to identify that declaration once. The one-edit control replaces the bad value with a string while keeping the body, provider, and task list intact.

Run `claudine sequence root.md --goose --dry-run --json` with this frontmatter and an existing `ok.md`.

```yaml
---
agent: goose
prompt: null
sequence: [{name: build, prompt: ./ok.md}]
---
```

The dry run exits 0 with no diagnostic. The live command stops before launch, exit 1, because frontmatter `prompt` must be a string. Replacing only `null` with `Continue.` gives dry exit 0 and one live launch with exit 0. The same false clean result occurs with a body step and with a formal YAML root.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R20-F2.1 | Invocation sequence mode | Markdown and formal YAML with `prompt: null` and an explicit prompt task, plus the Markdown body-step equivalent. Compare omission, a string, and an array. | Null exits 0 in dry run and 1 live with zero launches. An array already gives one schema refusal at the value in dry run and the wrong-type stop live. The absent declaration and string controls are admitted by their applicable modes. | Honor the root's authored null refusal in dry run, with one located prompt finding and the live stop point preserved. |
| R20-F2.2 | Direct inline prompt shape | Run `inline-compose` with `prompt: [please, continue]`, then with an optional local `$schema: {prompt: string}`. Replace the array with a string. | The first dry report gives two errors for one value, one with neither source nor hint. The optional declaration produces a dropped-optional warning and then says the present prompt is missing. Live refuses the original array. The corrected dry run exits 0. | One author-facing type refusal at the prompt value, with a concrete edit. Keep recovery and separate independent findings. |
| R20-F2.3 | Missing or null direct inline prompt | Omit `prompt:`, write `prompt: null`, then supply a string either in the file or with the existing caller setter for the omitted case. | Both bad cases have one error but no diagnostic source or hint. A supplied string clears the omission. `compose` with the same body and absent or null `prompt:` is clean. | Name the file for a missing property, or the proved value position for null. Offer the applicable correction without changing when a caller can supply an omitted value. |

A sequence's referenced prompt document has a separate live mode decision. An absent or null `prompt` there composes its body, and an array receives one located schema verdict. The same is true for the nested implicit body probes where the graph selects chained mode. Applying the invocation-root rule to those children would introduce a false failure. Empty and whitespace strings are admitted by the declaration check and go on to the composition outcome in R20-F4.

Claudine's [live root decision](claudine/cli/src/commands/wrap/sequence/mod.rs#L537) checks the value's presence and type. The [dry root mode](claudine/cli/src/commands/document_check/tasks.rs#L1273) selects inline mode only for a string and lets null fall through as chained composition. Direct inline live prevalidation checks the authored type before optional-value scrubbing. Share that declaration verdict in the dry pass, then reconcile the same `prompt` refusal across preparation and launch reporting. Keep the existing typed live cause and independently established findings. [Direct inline contract](claudine/cli/src/commands/compose/mod.rs#L519) · [Dry diagnostic projection](claudine/cli/src/commands/document_check/mod.rs#L1045)

### R20-F3 — Sequence reports present execution paths as authored paths

**Authority (spec).** The trail's `property` “is the authored path,” and the error-message standard requires a supplied value to be “attributed to its supplier.” Task, key, and reference context travels as typed data. [The trail](./spec.md#the-trail) · [Error-message standard](./spec.md#the-error-message-standard)

The defect class is reusing an execution address to describe a selected row's authored field. I expected the structured path and any source named in the message to agree with the file and token in the diagnostic. As a control I authored the field directly, then moved the same value through a map and corrected only the supplying value. For a reference I kept a valid old destination in the row so the active occurrence could be distinguished from an overwritten copy.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R20-F3.1 | Reference trail | `map(incoming, prompt)` replaces a valid `prompt:` with `./missing.md`. Repeat in intact children carried by `map(incoming, sequence)` and `map(incoming, group)`, and through a standalone task file. | The first error is correctly at `rows:3:13` but its final trail property is `sequence[0].prompt`. The moved children report their value positions at `rows:2:36` or `rows:2:44` with execution paths through `sequence` or `group`. The task-file error points at `task.yaml:2:9` with the outer `sequence[1].task` as its only field path. Fixing the supplied value clears the error. | Keep the outer occurrence and publish the authored leaf, such as `[0].incoming`, `[0].incoming.tasks[0].prompt`, or the prompt field in the standalone file. |
| R20-F3.2 | Typed grammar message | Supply a numeric `with:` or `when:` directly in a selected list, through a scalar map, or in a child under a mapped sequence or group. Correct it to an empty mapping or a valid expression. | The scalar map locates the incoming value at `rows:4:13`, but the message names the effective field. Mapped child messages name the invocation file or a path in its execution plan, while their structured source names `rows`. Correcting the supplying value clears the error. | Use the authored supplier for the location and property. Keep the construct name that explains why the value was judged as an overlay or guard. |
| R20-F3.3 | Provider and model data advisories | Map the same data into `agent` or `model`, or move a sequence child containing the data. Remove the supplying key as the clean control. | The key source is correct at `rows:4:3` for the scalar operand and `rows:2:45` for the nested sequence child. The final trail property still uses the effective address. A closed group leg uses its correct schema verdict and authored path. | Preserve the advice's provider meaning, but put the supplying key's address in the trail. |
| R20-F3.4 | Launch check inheriting the task trail | Select `release::map(incoming, with)` where `incoming.timeout` is `bogus` and the overwritten `with.timeout` is valid. Change the incoming value to `20s`. | The timeout diagnostic is correctly at `rows:5:25`, with the generic trail `sequence[0]` that leaves out the selected row's `release[0]` address. Changing the incoming value exits 0. | Give inherited task trails the authored row address. Preserve the already-correct value location. |

Directly authored task-field paths, shared schema-key findings, source-token locations, and links to those locations in unchecked rows agreed with the source in the same probes. The live missing-reference title and stop cause still name the missing target. Preserve them. The graph's typed row pointer already follows the selected operand. In Claudine, [`site_trail` and its reference and selection consumers](claudine/cli/src/commands/document_check/tasks.rs#L928) start from an execution property and append a field spelling, while [`task_error_source`](claudine/cli/src/commands/document_check/mod.rs#L1120) maps the same field back to its supplier for the source token. Use that authored lookup for the report's leaf and keep the outer occurrence. For typed grammar errors, have the message describe the field and cause without embedding a conflicting file or property. The live cause and its lifecycle identity can stay in the existing form. [Graph row pointers](claudine/lib/src/composition/sequence/preflight/check.rs#L454) · [Shared key projection](claudine/cli/src/commands/document_check/keys.rs#L214)

### R20-F4 — Empty inline prompts suggest editing the document body

**Authority (spec).** The empty-composition inventory says that the result must render only the established cause and that “The hint follows the cause.” The message standard requires one concrete step that can fix the problem. [Inventory](./spec.md#inventory) · [Error-message standard](./spec.md#the-error-message-standard)

The defect class is applying a body-specific explanation and edit to a value composed from frontmatter. With `prompt: ""` and existing Markdown text after frontmatter, a dry run should explain that the inline prompt is empty and tell the author to edit `prompt:`. I tested adding body text as an equivalent failing input, then changed only the prompt to a nonempty string as the positive control.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R20-F4.1 | Direct inline-compose, dry and live | `prompt: ""` or whitespace above a nonempty Markdown body. Append outside text, then give the property a string with prompt text. | Dry exit 2 names an empty prompt and says “add the prompt text after the frontmatter.” Appending more body text leaves the error. Live exits 1 before launch and says the document has no body or only whitespace. Changing the property clears the dry finding and reaches the provider live. | Describe the empty inline property, with an edit to the property. |
| R20-F4.2 | Sequence invoking inline composition | Use the same content as the invocation root's body step and as an explicit prompt document. Compare a root with an explicit prompt task that reads a different file. | Both actual inline previews give the body-edit hint. The live invocation-root preflight repeats it. The unrelated explicit prompt task runs cleanly, as expected. | Use the mode of the task actually composing the field, including the live preflight report. |
| R20-F4.3 | Conditional prompt content | The inline property has a single block with a literal false condition. Compare a chained body carrying that block. | Both diagnose the excluded block. The inline report cites “line 1” of the extracted prompt without identifying that frame and suggests adding “body” content. | Keep the proven block condition and identify the inline field as the place to edit. Use a file coordinate when proven, or label the prompt-relative line. Body guidance stays valid for the chained control. |

Claudine's [`push_empty_body`](claudine/cli/src/commands/document_check/preview.rs#L181) consumes the shared cause without using the prompt mode already present on the task. The [live empty-prompt block](claudine/lib/src/composition/error/render/provider.rs#L19) also uses the cause's document-body wording. Keep the Darkmatter cause classification and select the remedy from the composition mode or equivalent typed origin already carried by the error. Report a proven property location where available.

## Blocked Findings

None.

## Recurrence

- **R20-F1** is a missed sibling of [R7-F1](./review-7.md#finding-ledger)'s early-return sweep, especially its `.S8` row covering unread prompts and task failures. That sweep checked known prompt tasks and invalid root lists. It missed the outer `task:` classification, unsuccessful container admission, and the earlier root parse return. The current sweep covers the loaded and unread cases, including non-launching terminal tasks.
- **R20-F2** repeats the duplicate-verdict class of [R9-F2](./review-9.md#r9-f2--a-mixed-owner-schema-refusal-counts-the-same-malformed-task-twice) and [R18-F3](./review-18.md#r18-f3--direct-formal-yaml-sequences-count-the-same-refusal-twice) at a different boundary. The earlier repairs reconcile owner and task schema verdicts. The direct inline property guard and later schema publication still disagree, and the sequence-root mode decision can lose the refusal entirely. [R7-F4.S1](./review-7.md#finding-ledger) treated the unchanged typed prompt errors as allowlisted. These findings address the dry report and mode verdict, with those live error identities preserved.
- **R20-F3** is a missed sibling of [R18-F1](./review-18.md#r18-f1--selected-row-diagnostics-can-point-at-values-the-task-did-not-use), adjacent to [R19-F1](./review-19.md#r19-f1--selected-row-operators-hide-schema-findings-on-intact-child-keys). Those repairs established correct token positions and key ownership. The surrounding reference and selection trails and grammar message still use a different address. The instance sweep checks these publication paths and the shared key control.
- **R20-F4** is a missed sibling of [R15-F1](./review-15.md#r15-f1--sequence-diagnostics-recommend-edits-the-selected-task-rejects)'s unusable-edit class. That sweep checked caller edits across executable and object placement. The empty-prompt renderer still assumes the document body, even though inline composition consumes the frontmatter field.

## Input Robustness Matrix

The preceding repair changes which authored object the report uses after loading. It does not add a configuration loader. I checked the loaders touched by the feature at their public graph result and used CLI cases for source positions and report wiring. Invalid syntax or a refused shape produces an error at its proven source and dispatches no work from that input. Rows with a known boundary leave independent siblings available.

| Loader or validator | Admitted cases and exceptions | Public evidence |
| --- | --- | --- |
| YAML data and Markdown frontmatter | Block and flow forms, extensionless YAML data, implicit YAML null, and explicit null are read as authored. A second YAML document is refused and may have only a proven file location. | The Claudine graph tests check duplicate keys, trailing syntax, and document framing. The CLI refused duplicate and trailing YAML and malformed and duplicate Markdown frontmatter. The clean equivalents were admitted. R20-F1.4 covers the unchecked task walk omitted after a root parse refusal. |
| JSON and JSON5 | They share the sequence data loader. Comments and trailing commas are accepted where it applies JSON5 syntax. | The public graph and CLI refuse repeated keys and trailing tokens, retaining their source. Valid JSON and JSON5 are clean and the selected-row warning points to the supplied child. |
| JSONL and NDJSON | They share a record loader. A blank line adds no record. Reported positions still count physical source lines. | A duplicate or malformed record after a blank line gets a located refusal. The selected JSONL and NDJSON controls place the warning on the expected physical line. |
| Task and container grammar | A missing required root list differs from `sequence: []`, an explicit zero-task plan. Null and wrong scalar shapes are refused. The formal list and group-leg validators retain malformed elements, including all-invalid lists, as refusals. Lenient raw rows admit the supported scalar shorthand. An empty `with: {}` is valid. Removed keys are refused by presence, including null. | The graph tests and CLI controls compare clean, mixed, and all-invalid lists, the typed shape refusal, selected row roles, and the null/non-null removed-key contract. R20-F1 covers a downstream omission after admission refuses a branch. |
| Prompt declaration and mode | Chained compose admits omission and null. Direct inline-compose admits an omitted prompt when a caller supplies a string. Empty and whitespace strings advance to content checks. A sequence invocation root treats authored null as an invalid prompt, while a referenced prompt may use its body. | The public CLI comparisons in R20-F2 test omission, null, wrong whole type, empty, and a valid string at the appropriate entry points. The direct inline array is a whole-field type refusal, so its elements never enter a list validator. The content cases are in R20-F4. |

I checked the affected paths for load-bearing defaults, absence/null conflation, ignored parse errors, and silent filtering. The line reader skips blank records by design. JSON and JSON5 check duplicates before trusting their projected maps. The selected-key review uses typed authored paths after load. The failing null case comes from the separate mode decision after parsing. [Sequence source loaders](claudine/lib/src/composition/sequence/data.rs#L158) · [Public graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Selected key inspection](claudine/cli/src/commands/document_check/keys.rs#L214)

## Verification

| Public behavior | Verification level and evidence |
| --- | --- |
| Report completion, occurrence ownership, counts, exit codes, stream separation, help and forwarding, and the retired shell flag | Level 1 through the built CLI and the snapshot fixtures. Independent runs compared direct, inline, and sequence usage and load failures and exercised moved and repeated occurrences. Findings R20-F1–F4 report the mismatches found by those probes. |
| Reference suggestions, typed schema and parser refusals, positions, and editor parity | Level 1 through the public graph, CLI, Simplified Schema, and DMLS client. Editor parity exercises negotiated UTF-8 and UTF-16 positions with CRLF. The key occurrence tests and independent probes exercised the current iteration's expected positions and ownership. |
| Passivity, remote permission decisions, and initializer or task writes before later checks | Level 1 through process markers, loopback requests, and paired live/dry CLI fixtures. Level 2 compares a real approval prompt with the dry-run pane, where the check completes without prompting or executing the command. |
| Live preflight stop order and original lifecycle cause, and late failures left to their task turn | Level 1 through the live preflight baselines, including the earlier write that makes a later check possible and the case where report order differs from the live stop order. The mapped live removal probe reproduced the original typed cause, one displayed error, and zero launches. |
| Drawn terminal output and Darkmatter compatibility | Level 2 through detached tmux for Claudine approval, typed shell refusal, and file hyperlink and excerpt, and for Darkmatter report styling and narrow-width stacking on stderr. Level 1 covers Darkmatter's combined-report and legacy reference baselines, including the excluded-block case checked independently. The spec introduces no physical keyboard input contract. |

Fresh Level 1 selections passed 355 focused Claudine CLI cases, 76 public graph cases, 18 sequence source-resolution cases, 46 Simplified Schema, Darkmatter and DMLS cases, and 36 Darkmatter CLI cases. Further Claudine selections passed 132 cases for effects, body sections, one-row reporting and live preflight identities, and 22 cases for network permissions and sequence error rendering. All five detached Level 2 cases passed. Review 19 records the full area-level runs and tier-reachability check. This review reran the relevant selections on Linux.

The first 132-case run had six cases above five seconds during overlapping build and test work. The 16-core host's one-minute load was 22.04 near the batch and 20.60 when isolated retesting began. Each case passed alone below five seconds. The complete 132-case selection then ran at eight test threads and passed with zero slow cases, with one-minute load from 10.11 to 8.96. Nextest timings in seconds follow.

| Test under `dry_run_body_sections` | Loaded run | Isolated | Repeated selection |
| --- | ---: | ---: | ---: |
| `earlier_sequence_success_adds_section` | 5.174 | 3.223 | 3.398 |
| `earlier_side_effect_adds_section` | 5.429 | 3.175 | 3.338 |
| `entry_adds_prologue` | 5.137 | 3.242 | 3.429 |
| `entry_adds_epilogue` | 5.215 | 3.193 | 3.397 |
| `entry_replaces_blank` | 5.123 | 3.271 | 3.361 |
| `entry_merges_literal_section` | 5.345 | 3.752 | 3.885 |

## Implementation Record Corrections

I dated two corrections. Effectful sequence source expressions and templates now defer. The unchecked-work description now reflects the different behavior of direct steps and task-file references. Both corrections cite the verification. [Implementation log](./implementation-log.md#2026-11-29-review-20-corrections)

## Repair

> **started at:** 2026-11-29T07:41:11+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R20-F1 | Report branches omit passive actions or dependent checks when work passes through a reference or stops before execution. | fixed | The graph records the terminal executable, child-list admission, and the refusal that stopped admission. The report uses those facts for direct and referenced work. Verified by 625 CLI and 77 public graph tests with zero slow cases. |
| R20-F1.1 | A standalone prompt task's missing prompt blocks provider and inputs at that occurrence. | fixed | The direct and task-file cases each produced two linked rows under their own occurrence. The two neighboring prompts still previewed. |
| R20-F1.2 | An unavailable standalone task gets a linked task-level status or finer checks when its executable is known. | fixed | The missing definition produced one linked task row. A loaded task with `with: 3` or a closed-key refusal retained its known prompt role and produced two linked rows. An admitted task added none. |
| R20-F1.3 | Missing group, sequence, catalog entry, or refused child list gets one linked child status while siblings remain available. | fixed | The focused suite observed one linked tasks row for each unavailable group, sequence, catalog, entry, and inline or referenced child list. The admitted child remained reachable. The matrix took 5.238 s with two CLI invocations and 2.607 s after reducing it to one. |
| R20-F1.4 | A root parse refusal links the unchecked task walk. An explicit empty list is clean. | fixed | Malformed root frontmatter got one parse error and one linked tasks row. The explicit empty-list control exited 0 with no diagnostics. |
| R20-F1.5 | Referenced shell and action tasks describe their skipped work without dispatch. | fixed | Standalone shell and side-effect tasks each produced one info row with exit 0 and no marker. The direct passive descriptions passed in the same CLI module. |
| R20-F1.S1 | Direct and mapped prompt failures, direct group legs, admitted containers, and deferred sources keep their own statuses. | clean | Existing direct, mapped, and repeated prompt cases kept their linked checks. Group-leg, admitted-container, and deferred-source controls retained their distinct results. |
| R20-F1.S2 | Live preflight preserves typed refusal and hides passive info rows. | clean | The live baselines kept the original typed causes and zero launches. The missing-prompt live run exited 1 and omitted passive info rows. |
| R20-F1.S3 | Recovering checks of standalone task and group-leg containers retain identifiable healthy descendants beside malformed ones. | fixed | The refused child stayed under its own occurrence and the healthy sibling still previewed. The public graph excludes the refused child from admission and both closed container shapes still discover the healthy prompt. |
| R20-F1.S4 | An ambiguous or malformed task with unknown executable reports one linked task status; known roles use their specific statuses. | fixed | A multiply declared task produces one linked task status. The report leaves out provider and input guesses when it cannot determine an executable. |
| R20-F1.S5 | Missing or deferred root sources and refused command-backed lists describe the unavailable task walk with any established blocker. | fixed | A missing root and a blacklisted root source each link the task walk to their refusal. A pending picker gets an unchecked walk without a related location because no authored value supplied a source. |
| R20-F1.S6 | Direct and referenced shell commands refused by policy link the skipped command to the refusal without dispatching. | fixed | The direct and referenced shell refusals each linked the skipped command to the policy error and created no marker. |
| R20-F1.S7 | A group reached through a task file preserves group-scoped deferrals for nested body steps. | fixed | The direct and moved group controls both deferred their nested body’s `group` read. Neither reported an outside-group error. |
| R20-F1.S8 | A direct looping prompt leg inherits the same default operation through a task-file group. | fixed | The direct and moved group controls both deferred the implicit operation read in a looping prompt leg without a false empty result. |
| R20-F1.S9 | Preview totals count reached leaf tasks once and exclude referenced container wrappers. | fixed | The human report counted one preview out of two reached children. The outer task-file container added no preview target. |
| R20-F1.S10 | A referenced prompt leg preserves its own operation ahead of the group default. | fixed | An explicit operation on the referenced prompt leg composed its text without inheriting a spurious deferral from the group. |
| R20-F1.S11 | A reference deferred until launch keeps its single unchecked-task row and no missing-file error. | fixed | The isolated generated-prompt case reproduced two rows and passed in 2.237 s after reusing the existing deferral publisher. The 437-case selection passed with zero slow tests and retained linked checks for actual refusals. |
| R20-F2 | Declaration validation, mode selection, and publication disagree on the verdict for the same authored inline prompt. | fixed | Live and dry runs share the authored declaration rule and use the effective value only after it passes. The 708 CLI and 200 library recurrence tests passed with zero slow cases. |
| R20-F2.1 | Markdown and formal YAML invocation roots reject null once, across explicit prompt and implicit body tasks, preserving live stop. | fixed | Markdown explicit and body steps and formal YAML explicit steps each reported the authored null once at its value. Omitted and accepted strings were admitted. The array case had one typed report and null live runs exited 1 with zero launches. |
| R20-F2.2 | Direct inline-compose rejects an authored array once with location and hint, including with an optional schema. | fixed | The array case with and without the optional schema produced one located type error with expected and actual types and a string edit. A corrected string cleared the refusal. |
| R20-F2.3 | Direct inline-compose reports missing or null with the known source and fix, and an omitted value can still be supplied by the caller. | fixed | Omission named the file without a fabricated position and offered the command-line setter. Null pointed to the value and offered a string edit. The valid caller setter cleared the omission. |
| R20-F2.S1 | Chained compose, referenced prompts, and nested implicit body tasks retain their own absent/null and array rules. | clean | Direct chained composition, referenced prompts, and nested graph-selected body routes kept their absent and null controls. Arrays on the referenced and nested routes each retained one located schema error. |
| R20-F2.S2 | Earlier owner/child deduplication, independent findings, live lifecycle identities, and content checks retain their contracts. | clean | The earlier mixed owner and child reconciliation and one-row-per-cause tests passed. The sequence finalize handler still receives the original live lifecycle code. |
| R20-F2.S3 | Direct inline-compose applies the same authored inline-sequence mismatch rule in dry and live modes and preserves its precedence. | fixed | The shared guard reports the mismatch before prompt type in both routes. The dry report has a distinct registered code, a located command hint, and plain and JSON snapshots. |
| R20-F2.S4 | An optional schema cannot erase an authored invocation-root prompt type refusal before mode selection. | fixed | An authored array under an optional string schema now reaches the existing live mode check and refuses before provider launch. Dry run reports one type error with no optional-drop warning. |
| R20-F2.S5 | An independent schema violation remains reportable when a prompt declaration blocks composition. | fixed | The invalid `count` retained its own located schema verdict beside the single prompt refusal. |
| R20-F2.S6 | A string that passes the declaration rule can still be dropped by a valid optional schema constraint. Dry and live mode selection then agree on the cleaned value. | fixed | The enum control produced the existing optional-drop warning and a chained body preview with no false missing prompt. Live ran the corresponding body step successfully. |
| R20-F2.S7 | A malformed root prompt declaration leaves independent explicit task previews available. | clean | The malformed-root control still previewed the independent explicit prompt and withheld the preview that depended on the invalid declaration. |
| R20-F2.S8 | A caller setter fills an omitted direct inline prompt without overriding a malformed authored declaration. | fixed | Authored shape is checked before caller layers. A caller string filled an omission and an authored array still produced its own type refusal. |
| R20-F2.S9 | An independent section reference is checked when the inline declaration blocks preview. | fixed | A missing prologue retained its located reference error alongside the one declaration error. |
| R20-F3 | Report consumers use execution addresses to describe fields whose authored suppliers have different addresses. | fixed | The graph and report share typed supplier paths for fields, while task identities and the live stop stay intact. Final independent selections passed 45 CLI and 79 graph tests with zero slow cases. Earlier recurring cases verified their separately expected source facts. |
| R20-F3.1 | Scalar, nested, and standalone reference trails include the authored leaf while retaining the outer occurrence. | fixed | Scalar and nested mapped references kept their token positions and published the operand path. A standalone task kept `sequence[1].task` and added its own `prompt` field. |
| R20-F3.2 | Direct and selected overlay and guard grammar reports use the authored supplier in location and property and retain the construct and cause. | fixed | Direct and mapped numeric `with:` and `when:` cases retained the overlay or guard cause and named the actual supplier. Edits to that value cleared the refusal. |
| R20-F3.3 | Provider and model advisories carry the supplying key path and retain their meaning. | fixed | Both advisories kept their provider and model meaning. Scalar and moved-child cases named the supplying key instead of the effective field. |
| R20-F3.4 | Launch checks inherit the selected row's authored address and retain the supplied value's source. | fixed | The timeout still points to the invalid `incoming.timeout` token. Its inherited trail now uses `release[0]`. Editing the overwritten value kept the error and changing the incoming value to `20s` cleared it. |
| R20-F3.S1 | Selection publishers and other task-trail consumers use the same projection, with direct, shared-key, and live stop controls. | fixed | The earlier schema cases preserve the expected literal numeric-key leaf and coordinates. Repeated reads retain distinct callers. The live missing-reference control retains the typed stop and zero launches. |
| R20-F3.S2 | Plain grouped headings use the authored row address while retaining the occurrence label. | fixed | Human dry run and live preflight show the mapped task's label with its authored row address. The live refusal still names the missing target. |
| R20-F3.S3 | Ancestor frames use their own authored addresses and preserve the occurrence chain. | fixed | Nested reference and advice controls retain the enclosing occurrence and publish its authored row address ahead of the supplying leaf. |
| R20-F3.S4 | A template-supplied executable reference points to the template field that supplied it. | fixed | Root and mapped nested template references point to their template `prompt` token with the corresponding authored property. |
| R20-F3.S5 | A template-supplied launch overlay reports the authored value and retains the task occurrence. | fixed | A bad timeout supplied by a template uses the template's value position and retains the using task's trail. |
| R20-F3.S6 | Template-supplied provider and model advice identifies its authored key in root and nested lists. | fixed | Template step-data advice under the moved child points to the parent list's supplying template key. |
| R20-F3.S7 | Grammar errors for a template-supplied overlay identify the supplying field and preserve its typed cause. | fixed | The failed template overlay identifies `template.with` at the value and retains the mapping-shape cause. |
| R20-F3.S8 | Selected loop, lifecycle, and declaration errors describe their authored supplier and keep their respective causes. | fixed | Selected loop cap, lifecycle stack, and misplaced declaration tests retained the typed reasons and named the actual properties. A direct lifecycle message compatibility test passed. |
| R20-F3.S9 | Malformed task `with.agent` and `with.model` hints name and locate their authored values. | fixed | Both malformed `with.agent` and `with.model` values identify the mapped overlay field and its value token. |
| R20-F3.S10 | Typed launch refusals retain independently known timeout and interactive suppliers. | fixed | Typed launch refusal reports the winning timeout and interactive suppliers with the original conflict cause. |
| R20-F3.S11 | Computed list output identifies the authored expression without fabricating child field addresses. | fixed | The computed-list case points to `sequence` for the generated occurrence without inventing a child field position. |
| R20-F3.S12 | Descendants carried by a template-provided container list point to the template field and the descendant within it. | fixed | A refused child under a template-provided list points through the authored template and child index to its reference. |
| R20-F3.S13 | A typed shell approval refusal locates the command at its authored supplier. | fixed | The exact mapped shell probe located the `incoming` command and linked the unchecked row to that precise refusal. It dispatched no shell. |
| R20-F3.S14 | Referenced group, catalog, and standalone group grammar reports retain the outer occurrence and the authored file field. | fixed | All three exact controls produced a trail through the outer reference to the actual grammar field inside the file. |
| R20-F3.S15 | An unresolved provider identifies the authored overlay that supplied the rejected selection. | fixed | The unresolved own agent targets the authored overlay at `rows:3:21`. |
| R20-F3.S16 | A launch schema verdict retains the authored overlay value that it validated. | fixed | The mapped `with.yolo` verdict points to `rows:3:20`. The valid control in the prompt file stays clean. |
| R20-F3.S17 | Human headings use an authored raw array index or the formal sequence path as appropriate. | fixed | The exact live baseline checks `[1]` for raw arrays and `sequence[1]` for formal lists, preserving the multi-executable refusal. |
| R20-F3.S18 | The public graph ancestry stores the file that owns each authored property. | fixed | Retained the public file field and paired it with the authored property. The selected ancestor graph control locates both in `rows`. |
| R20-F3.S19 | Circular provider and model hints name the selection field and its actual authored source. | fixed | Both isolated live refusals now name their selection field, preserve the expression cause, and identify the value at `seq.md:6:20` or `task.md:3:8`. The typed stop remains available. |
| R20-F3.S20 | A rejected task agent names the field and its actual cause even when the caller supplies a provider flag. | fixed | The isolated live controls retain the evaluation or empty-list cause at `seq.md:8:14` and launch nothing. The 301-case selection passed with zero slow tests. |
| R20-F4 | Empty-content rendering chooses a body-specific explanation and correction for inline frontmatter content. | fixed | Dry and live publication share the classified cause and the input-specific remedy. All 408 scoped CLI and 261 preparation and error tests passed within the time limit. |
| R20-F4.1 | Direct dry and live inline-compose locate empty and whitespace prompts and direct the author to the property. | fixed | Empty and whitespace direct prompts got distinct causes and a `prompt:` edit despite populated Markdown bodies. The corrected property reached the fixture provider. |
| R20-F4.2 | Sequence root body steps and explicit prompt documents use their actual inline mode, including the live preflight report. | fixed | Sequence root body steps and referenced prompt documents both used the composing document’s inline source. Live preflight reported the inline edit, and an unrelated explicit task ran successfully. |
| R20-F4.3 | Excluded inline blocks retain their proven conditions with a correct line frame and prompt edit. Chained controls retain body guidance. | fixed | The inline block retained its false `review` condition and used a prompt-relative line with a property edit. The chained control kept its file line and body hint. |
| R20-F4.S1 | Other empty-prompt producers, typed cause, and earlier author-edit controls retain their contracts. | clean | Earlier chained cause, render, deferred-body, and preflight tests preserved their independent outcomes and existing typed boundary. |
| R20-F4.S2 | An empty caller setter identifies the caller's prompt as the input to edit. | fixed | An empty caller setter overrode a populated authored prompt and pointed only to the supplied value. A nonempty caller setter cleared the finding. |
| R20-F4.S3 | An empty task overlay identifies the supplying `with.prompt` value and how to correct it. | fixed | Dry run locates the task’s `with.prompt` token and its hint tells the author to edit that value. Live identifies the supplying overlay and stopped with zero launches. |
| R20-F4.S4 | The live stop line accurately describes an empty inline prompt and preserves the typed cause. | fixed | The live stop line names the empty inline prompt and its cause. The typed stop and chained wording controls passed. |
| R20-F4.S5 | An empty prompt supplied by a lifecycle action directs the author to that action’s overlay. | fixed | A live initialize-proxy overlay supplying an empty prompt identifies the lifecycle overlay and offers its edit with no guessed coordinates. |
| R20-F4.S6 | A referenced prompt’s compact live step failure includes the established cause and applicable edit. | fixed | Exact live failures for an authored referenced prompt and its overlay each described the winning input and how to correct it. |
| R20-F4.S7 | Formal YAML with CRLF line endings retains the exact position of the inline prompt value. | fixed | The formal YAML CRLF control locates the inline prompt value at line 3, column 9. |
| R20-F4.S8 | An inline expression that renders empty points to the expression without claiming a block was excluded. | fixed | The runtime expression control reports the prompt value, retains the rendered-empty cause and suggests checking the values the expression reads. |

### Outcome

**Complete** in 2 h 43 min 6 s. All finding and instance rows are closed.

Parent findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
The ledger contains 63 instance rows, with 57 fixed and 6 clean.

- `just build` and `just lint` passed in `claudine/`.
- `NEXTEST_TEST_THREADS=8 just test --status-level fail --final-status-level slow` passed all 15,472 selected L1 tests in 22 min 22 s, with 16 filtered out and zero tests at or above 5 s. The earlier attempts stopped at 9,016 and 12,539 tests. This run exercised the complete selection after the isolated repairs.
- `BISCUIT_TEST_REQUIRED_BACKENDS=tmux BISCUIT_L2_THREADS=4 just test-l2` passed all seven selected detached tmux tests with backend proof for the CLI and catalog generator.
- `just check-tier-coverage claudine` found zero stranded tests.
- `just publish-skills` installed the updated `use-claudine` caller skill. `git diff --check` passed for the repaired code and docs.
