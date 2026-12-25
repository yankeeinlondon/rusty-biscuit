---
$schema: feature-review.yaml
ready: false
findings:
  - id: R17-F1
    priority: high
    description: Referenced Markdown task and group documents lose shared key findings
    result: fixed
  - id: R17-F2
    priority: high
    description: Key locations reparse the same sequence source for each warning
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-29T01:04:20+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-17.md
previous: 2026-11-22-better-errors-and-dry-run/review-16.md
next: 2026-11-22-better-errors-and-dry-run/review-18.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-29T01:24:56+00:00"
---

# Review 17 — Better errors and a diagnostic dry run

The feature is **not production ready**. Review 16's reported repairs hold for their required cases. Two new findings remain. Moving a referenced task or group into Markdown frontmatter can hide independent key errors. Locating warnings in a generated task list can repeat whole-file parsing for each warning. Both repairs fit the existing specification and require no author ruling.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R16-F1 — Sequence key findings change with the source route | R16-F1.1–.12 and R16-F1.S1–.S12 | **verified fixed** | The seven representative CLI route probes and all 121 occurrence tests passed. The suite checks the full route, key, and report combinations from the ledger, with separate editor, source-position, and architecture-guard evidence below. | The YAML, JSON, and JSON5 closed-document cases in the original sweep are closed. R17-F1 is a newly found Markdown sibling. R17-F2 concerns the cost of locating verdicts. |
| R16-F2 — Tier coverage can replace the executable during Claudine tests | R16-F2.1–.4 and R16-F2.S1–.S2 | **verified fixed** | The real Cargo test preserved the fixture executable and confirmed the separate default build. The 105 consolidation tests and the Claudine recorder tests exercised the affected consumers. | None. |

| Required instance | Verification evidence |
| --- | --- |
| R16-F1.1 | Inline executable and inline nested-list fixtures retained one warning per occurrence. The independent inline probe placed it at line 5, column 5 and exited 2. Corrected and unrelated data keys are clean. |
| R16-F1.2 | Formal Markdown and YAML controls retain the warning. The repeated YAML file test returned the same key position under two distinct task trails. |
| R16-F1.3 | Whole Markdown and YAML root references reported each reached row, including template-supplied prompts. Null and populated removals produce one refusal. Independent template provider advice and the live stop were retained. |
| R16-F1.4 | The root and nested JSON and JSON5 cases assert the warning and refusal at the authored key, with separate corrected and unrelated controls. The commented, trailing-comma JSON5 probe exited 2 at the expected key. |
| R16-F1.5 | Raw and offset cases cover YAML, JSON, JSON5, Markdown frontmatter, JSONL, and NDJSON. The independent NDJSON probe located the second physical line after a blank record. The valid row remains previewable. |
| R16-F1.6 | Root and nested `-> rows` selections excluded the rejected key and warning on the formal list at the same ordinal. The independent `-> sequence` control activated only that list's row. |
| R16-F1.7 | The retained `wth` still warns through `name(label)` or `template(label)`. Using `map(wth, with)` supplies the prompt input without proposing a rename. The live fixture launches once. |
| R16-F1.8 | YAML, JSON, and JSON5 standalone tasks, group legs, and catalog entries retain the shared verdict and correction. Group removal retains the schema replacement, and an unselected entry stays out of the report. The Markdown versions of those roles extend the sweep in R17-F1. |
| R16-F1.9 | The human dry run, successful live advisory, and failed live report preserve the eligible warning. The successful fixture records one launch and the missing-prompt fixture records zero. |
| R16-F1.10 | The direct, nested, and root-referenced CLI parity fixture agrees with the embedded contract. The four editor cases compare code, message, advice, and exact authored span over UTF-8 and UTF-16 with LF and CRLF. |
| R16-F1.11 | The computed list supplies no authored rename. The command-backed fixture leaves the dependent check pending and its execution marker absent. |
| R16-F1.12 | Both root and nested `name(nmae)` and `template(nmae)` retain the input key without a rename. An unrelated retained key remains eligible. |
| R16-F1.S1 | `successful_root_reference_records_the_observed_rows` proves the public graph exposes the observed parse. The failed-observation roster tests retain attempted files while the occurrence tests preserve independent findings. |
| R16-F1.S2 | The occurrence, placement, and write-back collision cases are scheduled in Claudine Level 1. The repair's focused result accounts for its earlier loaded run and the isolated measurements below five seconds. |
| R16-F1.S3 | Distinct authored paths, separate uses of one row, and independent aggregate violations survive parser deduplication. The graph and CLI one-row-per-cause fixtures assert the identity decisions. |
| R16-F1.S4 | `operator_only_on_root_rows` locates the warning at `[0].wth` and its two controls clear it. |
| R16-F1.S5 | Selecting the formal list as data composes the selected Markdown body with its own warning. The unactivated template provides neither prompt nor finding. |
| R16-F1.S6 | Biscuit File's 34 locator tests in the repair run cover pointer tokens, quotes, comments, blank lines, and CRLF. The independent JSON5 and NDJSON probes reached those locators and verified the CLI positions. |
| R16-F1.S7 | An unresolved catalog name reports the lookup failure and publishes no other entry's key diagnostics. |
| R16-F1.S8 | Both the bracket-bearing offset key and the quoted numeric mapping key retain their literal source path and exact coordinates. |
| R16-F1.S9 | The invalid root `when` fixture retains the independently judgeable list-key finding without a preview. An independent live probe retained the earlier root refusal, exited 1, and launched nothing. Removing the root guard produced one launch and retained the warning. |
| R16-F1.S10 | The ownership test verifies that the child of one occurrence and the stopped second occurrence both own their appropriate verdicts. It rejects a duplicate row on the first ancestor. |
| R16-F1.S11 | The lifecycle source guard covers the constructor that attaches the removed key's authored site. Its consolidated library target ran the guard. |
| R16-F1.S12 | Both schema preparation paths derive the source context from the invocation. The context-construction guard and the occurrence fixtures verify the paths with a required resolution context. |
| R16-F2.1 | The real Cargo regression uses a target path containing spaces. The normal executable still reports `fixture` after the audit, and the audit's separate executable reports `default`. The four-area audit also kept the Claudine executable at device and inode `47:1292941` and built the audit executable at `47:1978217`. |
| R16-F2.2 | All 26 speech preparation cases passed in the current Level 1 run. Direct, proxy, retry, and initializer cases require the fixture marker and observe the expected preparations. |
| R16-F2.3 | The sequence and container ordering cases require the recorder before asserting order. The three-prompt and container cases passed in 1.521 and 1.199 seconds. The checked-in one-second condition budget bounds a failed recording check. The repair's forced default substitutions failed at 2.404 and 2.034 seconds. |
| R16-F2.4 | The shared command fixture validates support through the child source-open seam even for tests expecting zero preparations. Dry-run and disabled-settings controls still pass. The repair's forced default dry-run control failed at 0.797 seconds. |
| R16-F2.S1 | CI manifest listing carries its producer's target and features. The archive roster lists the already-built, relocated executables. Neither path rebuilds the selected local Claudine binary as part of a tier audit. |
| R16-F2.S2 | The repeated default and fixture capture regression checks the build and listing arguments. Both variants use the separate consolidation output path. |

The evidence above comes from the [Claudine CLI occurrence suite](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs), [source graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs), [editor parity tests](darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs), [Biscuit File locator tests](biscuit-file/lib/tests/l1/data_locations.rs), [Claudine recorder tests](claudine/cli/tests/l1/tts_prewarm.rs), and [consolidation tests](scripts/ci/test_consolidation.py). The earlier ledger has no open carryovers. Earlier reviews contain no human rulings requiring verification.

## Unblocked Findings

### R17-F1 — Referenced Markdown task and group documents lose shared key findings

**Authority (spec).** Phase 2 says “the check pass runs the schema validator over every sequence, group, and task document passively.” The removed-key contract explicitly covers standalone tasks, groups, and group legs where the parser refuses the key. A dry run accepts a referenced Markdown group with `max_paralel: 2` and exits 0. The equivalent YAML gives the capacity-key error and exits 2. An author can get a clean rehearsal even though the group still uses the default concurrency. A Markdown task with two misspelled keys also loses the second error. [Phase 2](./spec.md#phase-2--schema-derived-checks) · [Removed spellings](./spec.md#removed-spellings) · [Planned authored roles](./plan.md#phase-2--schema-derived-checks)

The defect class is selecting a schema that does not govern the reached object. Wrapping a supported referenced mapping in Markdown frontmatter should preserve its applicable schema verdicts, with positions adjusted for the delimiters. Fixing one of two keys must clear only that key's contribution. Correcting both must clear the error. Catalog filtering must preserve the chosen entry and ignore its neighbors.

For a minimal repro, make the first step of a root sequence `{name: outer, task: ./child.md}` and give `child.md` this frontmatter. Add a nonempty `x.md` and use an installed provider or a local fake.

```markdown
---
kind: task
name: leg
prompt: ./x.md
whem: 'true'
wth: {}
---
```

Run `claudine sequence root.md --goose --dry-run --json`. The Markdown report gives one `composition.failed` row for `whem` and says nothing about `wth`. It points at the value at 5:7. The same mapping in `child.yaml` gives one `dm.schema.unknown_key` row naming both keys, with their suggested edits and the key position at 4:1. Correcting both exits 0. Substituting `setup: null` produces the parser's lifecycle row in Markdown and the shared `dm.schema.removed_key` with a separate replacement hint in YAML.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R17-F1.1 | Markdown `task:` file | Two unknown keys, one corrected, both corrected, then a removed null key. | Parser-only `whem` when both are wrong. The removal uses `composition.lifecycle_invalid`. The corrected dry run exits 0. | One shared unknown-key row covering both keys, one after the first correction, and a shared removal at its authored key. |
| R17-F1.2 | Markdown `group:` file and its legs | Repeat the two-key and corrected variants on a leg. Put `max_paralel: 2` beside a null or populated `execution:` on the group. | The leg reports only the first typo. The group shows only the parser removal. With the capacity typo alone it exits 0, just like the corrected group. | Use the shared schema for both levels. The independent capacity typo and removal both belong in the group report. |
| R17-F1.3 | Selected entry in a Markdown group catalog | The same bad leg or group fields in `picked`, with a removed key in `unused`. Correct only the selected entry. | The chosen entry loses the shared diagnostics and exits 0 with only the capacity typo. The corrected entry exits 0 and the unused entry stays silent. | Preserve both shared key decisions at the chosen occurrence. Leave the unused entry out. |
| R17-F1.4 | Equivalent YAML and JSON-family references | Move the same closed task and group leg maps into YAML, JSON, and JSON5. Run the same mixed, typo-only, and corrected group and catalog cases in YAML, JSON, and JSON5. | The two-key report names both, a one-key variant names only the remaining typo, and the clean controls exit 0. The mixed group and catalog cases report both independent problems in all three formats, and the unselected entry stays silent. | Clean. Preserve the located shared verdicts on these routes. |
| R17-F1.5 | Inline and formal sequences, raw and offset step lists | Nest the same closed leg in an inline or external formal sequence, or select the containing step from raw YAML, JSON, JSON5, JSONL, NDJSON, or Markdown frontmatter data. | The shared row names both keys in each two-key probe. It carries the leg's authored location and task trail. Corrected controls exit 0. | Clean. Preserve these schema selection and occurrence decisions. |
| R17-F1.6 | Failed real preflight and successful launch | Run each Markdown reference with the two bad keys, then with valid keys. Inspect the text report and fake-provider marker. | The stopped report prints only the parser's first key, exits 1, and launches nothing. All three corrected references launch and exit 0. | Publish the same independently proven shared authoring findings before returning the original typed preflight cause. Preserve zero launches on refusal and the valid route's launch. |
| R17-F1.7 | Published registration through the editor | Open the bad Markdown task, group and catalog in DMLS, then open the equivalent YAML files and an opted-in Markdown sequence. | DMLS publishes no schema row in any of the three Markdown documents. The YAML files each report both typos at the first key. The Markdown sequence control publishes the existing advice. | Use the same shipped declaration for the applicable Markdown kind in the editor and CLI. Keep editor validation file-level and CLI catalog output scoped to the selected occurrence. |
| R17-F1.8 | Successful live advisory | Use the existing open-step sequence parity document and the successful live warning fixture. | The open-step warning appears at its authored key before launch. All three corrected closed references launch normally. | Clean. Preserve successful preflight and advisory filtering. |

Claudine CLI's `judge_keys` uses Darkmatter's Markdown validation report whenever it receives `Ok`. Darkmatter can return a valid, empty report when no applicable Markdown schema was selected. Claudine registers its standalone task, group, and catalog definitions as YAML kinds. A referenced Markdown document can therefore reach the task parser without its kind's shared key verdict ever being computed, even though the graph already holds the parsed frontmatter. Apply the existing shared declarations to the matching Markdown kinds, as the plan specifies. Use the observed frontmatter and the existing authored-key and occurrence projection in Claudine. A public CLI regression should exercise one Markdown case for each role, and an editor fixture should verify the registered contract. Keep parser acceptance, failure order, unrelated Markdown schemas, and successful launches under their existing rules. [Claudine CLI schema dispatch](claudine/cli/src/commands/document_check/keys.rs#L141) · [Darkmatter Markdown validation](darkmatter/lib/src/markdown/schemas/mod.rs#L1809) · [Claudine source loader](claudine/lib/src/composition/sequence/data.rs#L101) · [Live report](claudine/cli/src/commands/document_check/mod.rs#L1471)

### R17-F2 — Key locations reparse the same sequence source for each warning

**Authority (spec).** The sequence-walk contract says “Share loaded sources and prepared values within the invocation so each new check does not reread or reparse the same document.” A generated JSON task list with the same misplaced `whem:` field on every row is one source observation. The CLI parses that entire file again to put each warning on its key. [What the check pass walks](./spec.md#what-the-check-pass-walks)

The defect class is rebuilding a source-wide position index for each finding or consumer. An equivalent serialization of a selected list should preserve its warning count and exact authored key positions. Increasing the number of warnings should increase the number of position lookups while keeping source-wide preparation bounded per file. Correcting or changing the key to valid unrelated step data should clear that row's warning and preserve the task.

From the open prompt-row fixture, use a list of generated shell steps to remove prompt composition from the comparison. Each row has a distinct `name`, a passive `shell: printf never > launch-marker`, and `whem: 'true'`. Run `claudine sequence root.md --dry-run --json` with the root's `sequence:` referencing the list, and compare a control with `zebra:` in place of `whem:`. All six formats returned exactly 30 or 120 warnings, depending on list length, with exit 2. All controls exited 0. No run wrote the launch marker. The 400-row JSON pair took 4.37 seconds with warnings and 3.95 seconds without, with the full Level 1 run in progress. The JSONL pair took 4.28 and 3.91 seconds. The timings describe the complete command and include report construction. The redundant parse count comes from the call paths below.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R17-F2.1 | Selected YAML rows and Markdown frontmatter offsets | Place the warning on every row, then use the unrelated-key control. | Correct output. Claudine calls the full YAML position projector separately for each row with a verdict. Markdown also extracts the frontmatter range on each call. | Prepare one position map per observed source and locate all selected rows with it. |
| R17-F2.2 | Whole-source and selected JSON and JSON5 | Use the open-step warning and clean control in a formal list and in raw rows. Include a JSON5 comment and trailing comma. | Correct output. Location calls tokenize the full source and construct its parsed model once per key in both paths. | Reuse one parsed position index, or locate the requested pointers in a single pass per observed source. |
| R17-F2.3 | JSONL and NDJSON selected rows | Run the generated lists in both extensions. Check a blank-line control separately. | Correct counts and locations. Each key lookup parses every nonblank record to reconstruct the record boundaries before locating its key. | Reuse the source's record offsets or compute them once, and locate keys within their records. |
| R17-F2.4 | Direct and whole-reference YAML and Markdown schema reports | Use the same authored keys on formal root and nested sequences, then correct them. | Correct reports. The whole-document reports already share one position map across their results. The referenced YAML validate-by-text route still loads the observed document again for schema selection. Markdown consumes the existing parse. | Preserve the batched locations. Reuse YAML's admitted parse where it is already held and keep its current schema-selection rules. |
| R17-F2.5 | Selected occurrences, failed live preflight, and successful live advisory | Use the repeated-reference tests and the human/live consumer fixture to trace the same location call. | All consumers use the same checker. Referring to a two-row JSON-family file twice gives four located warnings under two distinct trails. The selected path caches the prepared schema by file and still repeats the position lookup inside the per-occurrence loop. Each report retains its expected launch behavior. | Reuse source positions across occurrences in each report pass. Keep verdicts scoped to their individual tasks. |
| R17-F2.6 | JSON-family byte-to-line conversion | Check authored locations after comments and blank records and at later rows of the generated list. | Locations are correct. After locating each key, the converter counts line breaks from the beginning of the file again. | Reuse line starts for the full batch and retain the current column and CRLF conventions. |
| R17-F2.7 | Computed lists and command-backed sources | Run the existing computed and skipped-command controls. | Clean. They have no authored data-row pointer for this location pass. The command fixture leaves its marker absent. | Preserve the passivity and authored-location boundary. |

Move position preparation out of the row and key loops. Reuse the existing YAML position map for the authored source. Batch the JSON-family lookups in Biscuit File so the token span or record table can serve all requested keys. A bounded position-preparation count through a public check, with several findings in one file and a second file as a control, would guard the contract without a timing threshold. Preserve the single-key APIs and existing format-specific positions. [Claudine CLI selected rows and location dispatch](claudine/cli/src/commands/document_check/keys.rs#L188) · [Biscuit File locators](biscuit-file/lib/src/data_locations.rs#L121) · [Biscuit File line conversion](biscuit-file/lib/src/source_position.rs#L39) · [Simplified Schema YAML position projector](simplified-schema/lib/src/positions.rs#L411) · [Darkmatter admitted YAML validation](darkmatter/lib/src/markdown/schemas/yaml_documents/mod.rs#L169)

## Blocked Findings

None.

## Recurrence

- R17-F1 is a newly found sibling of the format-dependent missed verdict in review 16, finding R16-F1.8. The repair covered YAML, JSON, and JSON5 and kept Markdown formal sequences working. The earlier sweep omitted Markdown frontmatter when the reached document's role was a standalone task, group, or catalog. Review 1's R1-F7 covered the related occurrence and parser deduplication decisions. This review checks the Markdown role through schema selection, authored placement, catalog filtering, and failed live publication. [Review 16 key finding](./review-16.md#r16-f1--sequence-key-findings-change-with-the-source-route) · [Review 1 key finding](./review-1.md#r1-f7--schema-key-findings-lose-task-occurrences-and-duplicate-parser-findings-high)
- R17-F2 is a newly found sibling of review 2's R2-F5 and review 3's R3-F4. Those repairs stopped independent consumers from reopening the same file. The key-location calls added in review 16 retain the shared bytes and then parse or project them repeatedly to report locations. The earlier observation tests counted file opens and would not detect this repeated in-memory work. The sweep checks the format locators, the selected and formal routes, and the report consumers. [Review 2 source reuse](./review-2.md#r2-f5--dry-run-checks-reread-the-same-permitted-sources-high) · [Review 3 local reads](./review-3.md#r3-f4--local-includes-and-schemas-are-reopened-across-dry-run-checks-high)

## Input Robustness Matrix

Invalid document and field shapes produce a located refusal at their boundary. A rejected task runs nothing and publishes no task artifact. Dry run can still report independent siblings. The findings above affect schema-key publication and position lookup after a successful read. The checked exceptions and the loader-specific controls are below.

| Validator or loader | Defined exceptions and verification |
| --- | --- |
| Sequence-source list and item shape | An explicit empty list is a no-op. A missing required list, authored null, or wrong-type list has a located refusal. A list resolved from an expression to null keeps its defined empty-list behavior. An invalid row leaves independently valid siblings available. Mixed and wholly invalid lists exercise the same row admission. The public graph tests check the outcome, and the CLI root and discovery cases check location and that blocked work stays unlaunched. [Public graph tests](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Root report checks](claudine/cli/tests/l1/dry_run_root_independent.rs) · [Discovery fixtures](claudine/cli/tests/l1/dry_run_discovery_shapes.rs) |
| Shared step, closed task, group, and catalog rules | Open step data is valid and opted-in advice is separate. Closed keys have a typed refusal and a schema-derived remedy. Presence of a removed key is refused with null or a populated value. A group cap is unlimited when omitted or null, and a positive cap is accepted. Shared declaration guards cover absence, null, type and shape. Real parser and published verdict agree except for the Markdown projection in R17-F1. [Claudine schema rules](claudine/lib/tests/l1/sequence_schema.rs) · [Simplified Schema validation contract](simplified-schema/lib/tests/l1/validation_contract.rs) |
| Markdown frontmatter and YAML | The loader tests reject duplicate keys and malformed content. YAML rejects a second document. Markdown keeps the body outside the frontmatter mapping, which remains available for eligible previews. The direct and offset controls locate the authored keys, including numeric and bracket-bearing mapping keys. [Public source loader checks](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [CLI position controls](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs) |
| JSON and JSON5 | The shared graph loader accepts comments and a trailing comma and refuses duplicate keys and trailing invalid input. The CLI tests locate the key token in both variants and retain clean and selected-occurrence controls. [Graph loader checks](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Biscuit File position checks](biscuit-file/lib/tests/l1/data_locations.rs) |
| JSONL and NDJSON | Blank lines do not create tasks and later diagnostics retain their physical line numbers. Duplicate keys and invalid, trailing content within a record are refused. Both extensions use one loader. An offset is a typed refusal because the root is always a list. [Source loading and offset tests](claudine/lib/src/composition/sequence/tests.rs) · [CLI line-delimited controls](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs) |
| Invocation settings and inputs | Omitted or null settings take their declared defaults where specified, and an empty mapping retains its defined meaning. Invalid permission settings retain their located refusal and defer dependent checks. Launch-time read values remain pending until the applicable stage. [Invocation fixtures](claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs) · [Launch value fixtures](claudine/cli/tests/l1/dry_run_launch_values.rs) |

I traced defaults, option deserialization, filtered elements, and discarded parse results on the changed input paths. `judge_keys` treats a successful, empty Markdown validation report as sufficient in the closed-kind case. The position lookup parses only retained verdicts but repeats source-wide work within one observed input. Both are recorded above.

## Verification

| User-facing requirement | Level and evidence |
| --- | --- |
| Dry run recovers and previews available tasks in authored order. Reports separate data and progress, honor help and usage precedence, and use the documented exit status. | Level 1 is appropriate for graph and CLI results. The fleet fixtures, independent root checks, usage controls, and occurrence probes cover the two report formats, continued traversal, and previews. The Markdown projection gap is R17-F1. [CLI report tests](claudine/cli/tests/l1/dry_run_check.rs) · [Root report tests](claudine/cli/tests/l1/dry_run_root_independent.rs) |
| Dry run starts no provider or command, writes no files or caches, and prompts for no input or approval. Allowed reads still work. | Level 1 uses isolated sources, fake-provider and command markers, loopback request counts, and captured prompt policy. Later-task and initializer-write tests compare the dependent dry decisions with live effects. The detached tmux shell-approval check adds Level 2 evidence for the terminal path. [Passivity tests](claudine/cli/tests/l1/dry_run_check.rs) · [Network policy](claudine/cli/tests/l1/dry_run_network_approval.rs) · [Task-turn writes](claudine/cli/tests/l1/dry_run_task_turn_writes.rs) |
| Real preflight retains typed cause, lifecycle routing and retry, report order, and task-turn failures. | Level 1 public graph and fixture tests verify cause and order, lifecycle identity and persisted state, plus launch and write markers. Review 14 records a Level 2 detached retry capture. Markdown stopped runs in this review preserved zero launches but missed shared rows as recorded in R17-F1. [Preflight baselines](claudine/cli/tests/l1/sequence_preflight_baselines.rs) · [Lifecycle identity](claudine/cli/tests/l1/lifecycle_wrapper_identity.rs) · [Retry capture](./review-14.md#verification) |
| Shared diagnostics have registered codes, authored positions, useful remedies, and applicable editor parity. Darkmatter retains reference recovery, warning policy and legacy output. | Level 1 schema, catalog, protocol, and CLI output tests are appropriate. The editor cases compare UTF-8 and UTF-16 positions with LF and CRLF. Darkmatter's combined report and legacy snapshots provide control evidence. R17-F1 and R17-F2 cover two remaining gaps in the key path. [Catalog guards](claudine/cli/tests/l1/error_guards.rs) · [Editor parity](darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs) · [Darkmatter combined report](darkmatter/cli/tests/l1/compose_combined_report.rs) · [Legacy output snapshots](darkmatter/cli/tests/l1/reference_report_baselines.rs) |
| Terminal rendering and output streams keep colors, links, widths, and status presentation. | Level 2 detached tmux captures in reviews 13, 14, and 16 prove the real-terminal paths. Review 17's direct terminal-report probes ran with redirected streams and count as Level 1. The feature has no requirement tied to the terminal's encoding of a physical keypress. [Darkmatter captures](./review-13.md#verification) · [Claudine captures](./review-14.md#verification) · [Review 16 captures](./review-16.md#outcome) |

Claudine’s `NEXTEST_TEST_THREADS=12 just test` passed all 15,303 selected Level 1 tests. The recipe skipped 16 outside its local selection, and no executed test reached five seconds. The run included all 121 key-occurrence tests and 26 speech preparation tests. The 105 consolidation tests also passed, including the real Cargo fixture isolation check. The tier audit found zero stranded tests across Claudine, Biscuit File, Darkmatter, and Simplified Schema. It preserved the normal Claudine executable's device, inode, size, and modification time.

The independent CLI and editor protocol probes used isolated temporary workspaces. The repair run supplies the four encoding and line-ending parity cases, the Biscuit File suite, and the three detached tmux captures. Review 16 records the full Darkmatter and Simplified Schema runs from before the repair. Review 17 uses the repair’s focused evidence for the changed editor and locator paths. Cross-platform verification follows the normal CI process.

## Implementation Record Correction

Updated the Rehost Document Check entry to describe the observed whole-reference and JSON-family support and the remaining Markdown gap. The dated note preserves review 16's historical observation and records the commands and controls that establish the current behavior. [Implementation log](./implementation-log.md#2026-11-29-review-17-correction)

## Repair

> **started at:** 2026-11-29T01:24:56+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R17-F1 | Schema selection for a reached mapping can ignore its authored kind when the container format changes. | fixed | The CLI and editor judge the authored mapping against the same registered kind data contract. Generic Markdown retains its layered schema. Claudine still assigns verdicts to each reached occurrence. |
| R17-F1.1 | Markdown task reference reports both unknown keys, each correction, and a located removal. | fixed | `markdown_task_keys` asserts two keys at 5:1, the surviving typo at 6:1, and a clean correction. `markdown_task_removal_uses_the_shared_replacement_at_its_key` asserts the null removal and replacement at 4:1. |
| R17-F1.2 | Markdown group and legs use their closed contracts and preserve independent capacity and removal findings. | fixed | `markdown_group_keys` and `markdown_group_keeps_capacity_typo_and_removal` cover the leg aggregate, corrected controls, capacity-only error, and independent null and populated removals with exact positions. |
| R17-F1.3 | Markdown catalog reports selected group and leg findings while excluding unused and missing entries. | fixed | `markdown_catalog_keys` and `markdown_catalog_scopes_capacity_typo_and_removal` assert the selected trail and exact findings. Corrected, unused, and unresolved entry controls emit no unrelated rows. |
| R17-F1.4 | YAML, JSON, and JSON5 task, group, and catalog controls preserve independent findings and corrected results. | clean | The occurrence and registration checks verified closed YAML, JSON, and JSON5 roles, corrected controls, and the shared JSON5 group removal. Unselected entries remain silent. |
| R17-F1.5 | Inline and formal sequences and raw and offset lists retain their task trails, authored spans, and clean controls. | clean | The occurrence matrix verified inline and formal sequences, raw and offset selections, missing and extra rows, exact placement and task trails, and corrected or unrelated keys. |
| R17-F1.6 | Failed live Markdown references publish shared findings and the original preflight cause with zero launches. Corrected references launch. | fixed | The three `live_keeps_shared_keys_and_original_refusal` cases assert the shared report before the original failure, exit 1 and zero launches on refusal, and a single launch on correction. |
| R17-F1.7 | DMLS uses the shipped contract for all three Markdown roles, with file-level validation and Markdown sequence and YAML controls. | fixed | The DMLS parity cases verify matching YAML and Markdown findings, exact ranges, and independent unused catalog findings at file scope. The four existing UTF-8 and UTF-16 sequence controls passed. |
| R17-F1.8 | Successful live sequence advisory and valid closed references preserve launch and advisory filtering. | clean | `whole_file_root_advice_reaches_human_dry_run_and_live_reports` kept the authored warning and one launch. Its independent failure control and all three corrected Markdown role launches passed. |
| R17-F1.S1 | Recurrence coverage for shared declaration selection, authored placement, occurrence ownership, and parser deduplication. | fixed | The ownership unit tests, repeated occurrence cases, and live refusal fixtures assert that separate occurrences retain their verdicts and the shared aggregate suppresses only the corresponding parser row. |
| R17-F1.S2 | Closed kinds with prompt or sequence fields select the role declaration without picking up the generic inline or sequence trigger. | fixed | `referenced_markdown_kinds_select_only_their_own_trigger` covers prompt and sequence task fields, group lifecycle, and catalog metadata. Ordinary prompt and agent controls retain their expected triggers. |
| R17-F1.S3 | Schema layering cannot legalize a misspelled key on a closed Markdown role. Preserve YAML parity, applicable author declarations, and the open catalog root. | fixed | The selector requires a matching literal-kind trigger, a payload declaring that kind, and one registered kind definition. The CLI and editor agree on task and group declarations, preserve a legal task container declaration and the open catalog root, and pass the ordinary authored-redeclaration control. |
| R17-F1.S4 | The shipped-schema corpus classifies each registered Markdown role trigger as a trigger in its parse and resolution sweeps. | fixed | Both sweeps failed alone before the inventory fix. One shared exception list now classifies all three role triggers and retains inline payload checks. All 28 scoped corpus tests passed. |
| R17-F1.S5 | Embedded trigger shape fixtures mutate the intended condition after the closed-role exclusions are added. | fixed | The old pointer failed alone. The shared matrix now targets the intended `start` operand. All 72 scoped tests passed across YAML and JSON and both installed and embedded tests, including the unchanged inline-composition combinator. |
| R17-F1.S6 | The disk-free registration fixture expects all shipped triggers and still proves their payloads apply without disk schemas. | fixed | The old three-trigger expectation failed alone. The shipped inventory drives both the disk-free expectation and removal of shipped triggers from the hostile-only fixture. All three focused tests passed, including exact role selection. |
| R17-F1.S7 | The Simplified Schema embedded-source corpus resolves all six trigger payloads from supplied bytes, and the editor documentation lists each trigger and YAML kind. | fixed | The isolated corpus count first failed at three of six. The three added sources passed both match and payload resolution. The editor and repo skill inventories now list the shipped roles. |
| R17-F2 | Location projection rebuilds source-wide position data for individual findings or consumers. | fixed | The report uses one source-scoped map for YAML and Markdown schema positions and one JSON-family key/value index per observed file. Fallback lookups share retained text and keep their own exact lexical YAML rules. |
| R17-F2.1 | Selected YAML and Markdown frontmatter offsets share one authored position map, with a clean unrelated-key control. | fixed | Both `formal_and_selected_…_share_authored_positions` cases assert two exact findings with one preparation on the same source. The selected matrix keeps corrected and unrelated keys clean. |
| R17-F2.2 | Whole and selected JSON and JSON5 reuse source-wide position preparation, including comment and trailing-comma positions. | fixed | Whole JSON and JSON5 and selected raw and offset controls preserve their verdicts. The repeated JSON5 fixture includes a comment, trailing commas, CRLF, and five exact rows. |
| R17-F2.3 | Selected JSONL and NDJSON reuse record offsets and preserve blank physical line positions. | fixed | The JSONL and NDJSON selection fixtures retain exact blank-record locations. The report reuses the graph’s observed ranges. The NBSP case proves placement at 3:3 and clean corrected and unrelated controls. |
| R17-F2.4 | Formal root and nested Markdown and YAML retain batched positions and reuse the admitted YAML mapping for schema selection. | fixed | Claimed YAML kind and root schema precedence use the admitted graph parse and unchanged selection rules. Direct YAML opens its source once. Formal and selected YAML and Markdown share the authored projection. |
| R17-F2.5 | Repeated references, dry reports, failed live publication, and successful advisories reuse positions while retaining task-specific verdicts and launch behavior. | fixed | Two uses of one JSON5 source retain four warnings under distinct task trails. A second file has its own index and warning. The existing human dry-run and live advisory and refusal tests verified report and launch behavior. |
| R17-F2.6 | JSON-family offset conversion reuses line starts while preserving Unicode scalar columns and CRLF. | fixed | Line starts and UTF-8 continuation offsets are prepared once. Biscuit File tests assert exact scalar columns, CRLF positions, out-of-range offsets, and offsets inside a scalar. |
| R17-F2.7 | Computed and command-backed sources retain the authored-boundary and passive behavior. | clean | The computed list still has no authored rename. The command-backed list remains unchecked and leaves the execution marker absent. |
| R17-F2.S1 | Recurrence coverage distinguishes retained file observations from repeated in-memory preparation and checks independent sources. | fixed | The local and remote shared-observation tests passed. Public CLI counters assert one preparation per source alongside exact findings for both independent and repeated observations. |
| R17-F2.S2 | Whole YAML diagnostics preserve the YAML kind and root schema precedence and the graph’s existing admission boundary. | fixed | The YAML admission tests compare retained and ordinary loading, including invalid input and projection bounds. Darkmatter’s 29 selected YAML document and registration tests retain precedence and fallback. |
| R17-F2.S3 | Single-key locators and batched positions agree with independently expected coordinates, including duplicate and escaped keys, Unicode, and CRLF. | fixed | The 38 Biscuit File locator checks include exact single and indexed coordinates, escapes, last duplicate keys, blank records, Unicode, CRLF, and missing or malformed pointers. |
| R17-F2.S4 | Root and task diagnostic fallback locators reuse the observed source and preserve authored key, value, and file-only placement. | fixed | Exact lexical YAML lookups reuse one source map and retain block key, value, and absence decisions. JSON fallback findings still name the value. Claudine’s discovery and direct-YAML one-open controls passed. |
| R17-F2.S5 | JSONL positions follow the sequence graph’s admitted records, including its whitespace handling and physical lines. Biscuit File retains its own strict reader contract. | fixed | The preserved pre-repair CLI gave a file-only finding for an accepted NDJSON record surrounded by NBSP. The repaired CLI reports 3:3. The Biscuit File JSON Lines reader keeps its own whitespace contract. |

### Outcome

**Complete** in 1h 41m 57s.

Parent findings: `total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed`.
All 27 instance rows are closed. No open IDs remain.

| Area | Final Level 1 command and result | Lint |
| --- | --- | --- |
| Biscuit File | `just test` passed 1,350 selected tests and six minimal-feature tests. | `just lint` passed. |
| Simplified Schema | `just test` passed 2,661 selected tests and 2,237 no-default-feature tests. | `just lint` passed. |
| Darkmatter | `NEXTEST_TEST_THREADS=12 just test --no-fail-fast` passed all 18,612 selected tests. | `just lint` passed. |
| Claudine | `NEXTEST_TEST_THREADS=10 just test --no-fail-fast` passed all 15,337 selected tests. | `just lint` passed. |

- Claudine `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_dry_run_asks_no_shell_approval_in_tmux level2_preflight_shell_denial_renders_status_block_in_tmux level2_invalid_file_reference_renders_headline_excerpt_and_osc8_link_in_tmux` passed three detached cases.
- Darkmatter `BISCUIT_TEST_LEVEL_REQUIRED=2 just test-l2 level2_compose_refusal_styles_the_report_on_stderr_with_stdout_redirected level2_compose_refusal_stacks_at_the_width_of_stderrs_pane` passed two detached cases.
- `just check-tier-coverage biscuit-file simplified-schema darkmatter claudine` passed with zero stranded tests. `just shipped-schemas` and the Claudine and Darkmatter `just publish-skills` recipes succeeded.

No test reached five seconds in the final Level 1 runs. An earlier loaded Claudine run recorded three slow cases on a 16-core host with one-minute load averages of 26.33 during the schema matrix and 22.78 near the CLI snapshot. Each passed in isolation and in the final full run.

| Earlier slow case | Loaded run | Isolated run | Final full run |
| --- | --- | --- | --- |
| `embedded_yaml_action_initialize_bundle::wrong_type_one_element` | 5.160 s | 3.336 s | 3.432 s |
| `json_action_initialize_bundle::wrong_type_one_element` | 5.111 s | 3.388 s | 3.642 s |
| `dry_run_check::an_unknown_task_field_offers_its_near_miss` | 5.010 s | 3.215 s | 3.444 s |

The workspace-wide whitespace check flagged a pre-existing added blank line at the end of `claudine/lib/src/composition/schema/tests.rs`. The tracked diff passed `git diff --check` with that unrelated file excluded.
