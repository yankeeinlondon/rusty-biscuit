---
$schema: feature-review.yaml
ready: false
findings:
  - id: R18-F1
    priority: high
    description: Selected-row diagnostics can point at values the task did not use
    result: fixed
  - id: R18-F2
    priority: high
    description: Fallback diagnostics lose positions in supported YAML representations
    result: fixed
  - id: R18-F3
    priority: high
    description: Direct formal YAML sequences count the same refusal twice
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-29T03:07:15+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
implemented-by: codex
repaired-on: "2026-11-29T06:38:55+00:00"
next: 2026-11-22-better-errors-and-dry-run/review-19.md
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-18.md
previous: 2026-11-22-better-errors-and-dry-run/review-17.md
---

# Review 18 — Better errors and a diagnostic dry run

The feature is **not production ready**. The Markdown role schema repairs and the source-index reuse repairs from review 17 hold for their original cases. Three new findings affect authoring reports. Selected rows can direct the reader to an overwritten value, valid YAML layouts can lose their source positions, and a direct formal YAML sequence can count one refusal twice. All three can be repaired within the existing decisions.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R17-F1 — Referenced Markdown task and group documents lose shared key findings | R17-F1.1–.8 and R17-F1.S1–.S7 | **verified fixed** | The shipped CLI aggregates both keys in referenced Markdown task, group leg, and selected catalog cases. Corrections and live runs behave as expected. DMLS exercises the equivalent YAML and Markdown mappings through its client protocol. The installed and embedded schema suites exercise the trigger inventory. | None for these instances. |
| R17-F2 — Key locations reparse the same sequence source for each warning | R17-F2.1–.7 and R17-F2.S1–.S5 | **verified fixed** | The report retains one deferred position map or JSON-family index per observed source. The public counter tests assert both preparation counts and exact positions under multiple task occurrences. The ordinary fallback and preflight cases retain their coordinates. | R18-F1 and R18-F2 are separate cases of selecting the wrong address or representation for a lookup. |

| Required instance | Verification evidence |
| --- | --- |
| R17-F1.1 | The Markdown task probe returned one shared row for `whem` and `wth` at 5:1. The declared test cases check both corrections and the located null removal. |
| R17-F1.2 | The Markdown group probe returned separate rows for the capacity typo and null `execution` at 3:1 and 4:1. The group leg case asserts the two-key aggregate. Capacity-only, populated removal, and corrected controls are exercised by the occurrence suite. |
| R17-F1.3 | The selected Markdown catalog probe returned the typo and removal at the picked entry's keys. The unused entry's separate removal stayed silent. The corrected and unknown-name cases exercise the entry boundary. |
| R17-F1.4 | The shared YAML, JSON, and JSON5 cases retain their closed task and group-leg errors and their corrected controls. The JSON-family catalog cases exclude the unselected entries. |
| R17-F1.5 | The CLI occurrence cases assert raw, offset, inline, and formal list findings with authored spans and task trails. The independent formal YAML and Markdown probes both associated the warning with the reached task. |
| R17-F1.6 | All three declared live Markdown role cases require the shared keys before the original failure, exit 1 with zero launches, and verify a single launch on correction. |
| R17-F1.7 | The DMLS client tests verify positions and messages for all three Markdown roles against their YAML controls. The catalog's unused entry remains visible when the editor validates the whole file. All four Markdown sequence encoding and line-ending cases pass. |
| R17-F1.8 | The human dry-run and live advisory fixture retains the authored warning, and the valid live route records one launch. |
| R17-F1.S1 | The occurrence ownership and parser deduplication tests check repeated files, distinct authored paths, and independently owned stopped branches. |
| R17-F1.S2 | The disk-free registration test checks only the declared role trigger for referenced kinds. The task controls carry `prompt:` or `sequence:`, and the ordinary document controls still select their usual triggers. |
| R17-F1.S3 | The CLI and DMLS test that an authored schema cannot legalize a typo on a closed task or group. A task's legal inline sequence declaration and the catalog's open root remain usable. |
| R17-F1.S4 | Darkmatter's shipped schema corpus ran with the three role triggers present in its parse and resolution inventory. |
| R17-F1.S5 | The installed/embedded matrix and the embedded YAML and JSON trigger cases run with the changed condition path. The positive control and malformed condition cells are selected. |
| R17-F1.S6 | The disk-free installed registration cases and hostile-trigger control use the shipped trigger inventory. |
| R17-F1.S7 | Simplified Schema's shipped corpus checks match and payload resolution from the six supplied trigger sources. The DMLS docs and Claudine repo skill list the three Markdown roles. |
| R17-F2.1 | The formal and selected YAML and Markdown fixtures each verify two authored positions with one preparation. The corrected and unrelated-key matrix cases retain their clean results. |
| R17-F2.2 | Whole JSON and JSON5 and their selected-row controls keep their findings. The repeated JSON5 index case includes a comment, trailing commas, CRLF, two occurrences, and a second source. |
| R17-F2.3 | JSONL and NDJSON cases locate keys after physical blank lines and preserve the admitted record boundaries. The NBSP control retains its exact key position. |
| R17-F2.4 | Direct YAML opens the source once. The referenced YAML branch supplies the retained parse to YAML admission. Markdown retains its observed frontmatter. The formal Markdown and YAML CLI probes report the authored keys. |
| R17-F2.5 | Repeated JSON5 references preserve task trails while sharing the source index. The existing human and live advisory and refusal cases exercise the other report consumers. |
| R17-F2.6 | Biscuit File's locator tests verify Unicode scalar columns, CRLF, bounds, and an offset inside a scalar. The index reuses the retained line and continuation offsets across lookups. |
| R17-F2.7 | The computed list has no authored key edit. The command-backed list leaves the dependent check pending and the command marker absent. |
| R17-F2.S1 | Shared-observation CLI tests exercise both local and loopback sources. The repeated and independent source counters distinguish reuse from a repeated preparation. |
| R17-F2.S2 | Simplified Schema tests compare the retained YAML parse with ordinary admission. Darkmatter tests the selection order for a claimed kind and a root schema. |
| R17-F2.S3 | The Biscuit File locator suite covers both lookup entry points against independently expected coordinates for escaped keys, duplicate keys, blanks, CRLF, and Unicode. |
| R17-F2.S4 | Block YAML, Markdown frontmatter, JSON and JSON5 gave the expected value positions for the ordinary malformed guard controls. Root discovery checks cover a proven key, value, and an absent position. The repair retains one source map for these lookups. |
| R17-F2.S5 | Claudine reuses the record ranges from its own admitted parse. The guard and warning controls keep physical line positions after blanks. Biscuit File's standalone JSON Lines contract is unchanged. |

Earlier finding ledgers have no open carryovers. Earlier reviews contain no author rulings. The checked-in tests named above are in the [Claudine occurrence suite](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs), [shared-observation suite](claudine/cli/tests/l1/dry_run_shared_observations.rs), [installed registration suite](claudine/lib/tests/l1/installed_registration.rs), [DMLS parity suite](darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs), and [Biscuit File locator suite](biscuit-file/lib/tests/l1/data_locations.rs).

## Unblocked Findings

### R18-F1 — Selected-row diagnostics can point at values the task did not use

**Authority (spec).** The error-message standard requires the author’s actual location and says that a supplied value is “attributed to its supplier.” The reference check must retain the written reference. In a generated task list with a default `prompt:` and a `candidate:` column, `map(candidate, prompt)` uses the candidate. The report correctly names the missing candidate file and points to the discarded default. Editing the line shown in the report leaves the error in place. [Error-message standard](./spec.md#the-error-message-standard) · [Reference checks](./spec.md#checks)

The defect class is locating an effective task property by reparsing its display address as if it were the authored source. Renaming the selected list key and updating its reference should preserve the finding and its exact value location. Moving a value through a source operator should keep it attributable to the field that supplied it. Fixing only that field must clear the refusal.

Put this in the frontmatter of `root.md`.

```yaml
sequence: ./steps.yaml -> rows::map(candidate, prompt)
```

Create `steps.yaml` with these four lines.

```yaml
rows:
  - name: leg
    prompt: ./x.md
    candidate: ./missing.md
```

With an existing `x.md`, `claudine sequence root.md --goose --dry-run --json` exits 2 and reports `./missing.md` at `steps.yaml:3:13`. The source is line 4, column 16. The live command reports the same old line, preserves the preflight refusal, exits 1, and launches nothing. Changing only `candidate` to `./x.md` clears the dry-run refusal and the local fake provider launches once in the live control.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R18-F1.1 | Missing `prompt:` in a root or nested selection | Replace an existing valid reference with a missing candidate. Compare a directly authored missing reference and a valid candidate. Repeat through YAML, Markdown frontmatter, JSON, JSON5, JSONL, and NDJSON. | The moved value points to the discarded `prompt:`. Direct authoring points to the actual missing value. The valid controls clear the refusal. | Locate `candidate:` when it supplied the reference. Keep direct reference positions. |
| R18-F1.2 | Missing `task:`, `group:`, and `sequence:` within root and nested selections | Repeat the replacement, direct authoring, and valid controls for each executable. | All three point to the old field on line 3 instead of the selected candidate on line 4. Direct references and good controls behave as expected. | Use the source operand while preserving the executable noun and task trail. |
| R18-F1.3 | Selected task grammar and overlay validation | Supply a number through `map(candidate, prompt)`, `map(candidate, when)`, or `map(candidate, with)`. Compare directly authored invalid values and valid controls. | The numeric `prompt:` refusal names the root Markdown file in both raw and offset selections, with or without the operator. The mapped guard points to the old string. The mapped overlay with no previous `with:` gives only the file. A directly authored guard in the same selected file has its position. | Locate the actual source value, including ordinary retained fields and mapped operands. |
| R18-F1.4 | Claudine's provider/model step-data advisories and launch settings | Replace authored `agent` and `model` values. Replace `with: {timeout: 20s}` with a candidate containing `timeout: bogus`. | The advice names the replacement and locates the old destination key. The timeout refusal names `bogus` and points at `20s` at 5:16. | Locate the actual source operand, including the nested timeout value. |
| R18-F1.5 | Literal list offsets before and after a row exists | Select a literal `"batch[0]"` key with a bad guard, compare an equivalent `batch` key, then change the guard to `"true"`. Also select a scalar at the literal key. | YAML, Markdown, JSON, and JSON5 lose the position with brackets in the key. The ordinary key reports the same bad guard with its position. The scalar offset refusal also loses the scalar position. | Keep literal offset segments through both list admission and row lookup. |
| R18-F1.6 | Task-level findings | Generate the task's name with `name(candidate)` on a bodyless task. Add a second executable through a mapped prompt. | The bodyless finding anchors at its existing `name:` key. The conflicting-executable finding anchors at the row. Adding a valid prompt to the first and removing the extra executable from the second each clears the finding. | Clean as row anchors. Preserve task-level ownership. |
| R18-F1.7 | Shared schema-key advice and parser deduplication | Keep a literal bracket-bearing list key and test a retained typo, consumed typo, and corrected key. Compare repeated occurrences. | The existing occurrence cases verify the typed authored pointer, suppress unsafe renames for consumed keys, and retain independent tasks. | Clean. Keep the typed key path and advice boundary. |
| R18-F1.8 | Publication and independent checks | Run the mapped missing reference in human dry run and live preflight. Compare corrected runs and the computed and command-backed list controls. | The live report repeats the old location and returns the original refusal. Clean controls launch once when live, while all dry runs launch nothing. Computed and command-backed sources provide no authored row for a lookup. | Apply the same proven-location decision to both reports while retaining the old failure and deferral behavior. |

Claudine already keeps a typed authored row pointer for schema-key findings. Its fallback reporters often rebuild a path from the display string and append the effective field name. Use the authored row address and the operator's known input field for these lookups. Carry the offset's literal segments before a row exists. For generated values with no proven authored token, keep the row or file anchor. A single shared lookup for selected values is smaller than adding separate operator tests and translations to each renderer. [Selected row coordinates](claudine/lib/src/composition/sequence/preflight/check.rs#L458) · [Source operators](claudine/lib/src/composition/sequence/data.rs#L435) · [Task report and parser projection](claudine/cli/src/commands/document_check/tasks.rs#L590) · [Launch setting locations](claudine/cli/src/commands/document_check/launch.rs#L382)

### R18-F2 — Fallback diagnostics lose positions in supported YAML representations

**Authority (spec).** The error-message standard requires “the file and position” where proven. The report format also requires a location when known. The same valid YAML task can place its missing prompt reference in a block mapping or in an inline mapping. Claudine identifies the missing target in both cases and drops the value position in the inline form, even though the schema position map already projects these inline YAML nodes from the observed source. [Error-message standard](./spec.md#the-error-message-standard) · [Report formats](./spec.md#report-formats)

The defect class is choosing a fallback source locator that cannot address the representation the loader already admitted. Rewriting a mapping or sequence in YAML's inline form, or using the supported extensionless YAML reference, should preserve the failure and locate the authored value in the new layout. Fixing only that value should remove the finding.

Put `sequence: [{name: leg, prompt: ./missing.md}]` on line 2 of a Markdown document between frontmatter fences. The dry run and live preflight report the missing prompt with only the file. Expressing the same list with a block sequence and mapping gives a line and column. The same inline syntax supports precise positions for shared key findings. A separate inline group-leg probe placed its `wth:` finding at 2:72.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R18-F2.1 | Referenced YAML task, group, catalog, formal sequence, and raw list | Put the same missing `prompt:` in a block then an inline collection. Correct the file reference. | Block forms report the value. Inline forms report the file alone. Corrected controls exit 0. | Use exact authored value positions for both layouts when they are available. |
| R18-F2.2 | Direct YAML sequence and Markdown frontmatter | Use the same block and inline reference mappings. Compare `when: 8` in an inline versus block task in the Markdown root. | The direct YAML block reference reports 4:13 and the Markdown block guard reports 5:11. Their inline equivalents have no position. Referenced Markdown reports show the same layout split. | Retain frontmatter delimiter offsets and locate the exact value regardless of layout. |
| R18-F2.3 | Extensionless YAML in the referenced source loader | Remove only the YAML suffix for a task, group, selected raw or offset list, or formal sequence. Use a malformed guard or group capacity and its valid control. | The loader admits the same YAML and still judges the field. The extensionless variants give file-only diagnostics where the block YAML with a suffix gives a line and column. | Locate according to the admitted format. |
| R18-F2.4 | JSON family and parser-reported positions | Use the compact JSON equivalent, plus malformed loader fixtures for YAML, JSON5, and JSON Lines. | Compact JSON keeps positions. A parser-supplied coordinate passes through independently of the fallback. A second YAML document with no parser coordinate stays file-only. | Clean. Keep existing parser positions and the honest file-only result where the source cannot prove more. |
| R18-F2.5 | Shared key positions and live report | Compare the inline key probe, the index counters, and the inline missing-reference live preflight report. | The inline key gets its position. Live preflight exits 1 and prints the same file-only reference as dry run. No task launches. | Keep shared key positions and source reuse. Cover the fallback on both report paths. |
| R18-F2.6 | Direct compose and inline-compose launch checks | Write `timeout: bogus` in a block or flow frontmatter mapping, then change it to `20s`. | The block mapping locates the timeout at 3:10 in compose and 4:10 in inline-compose. Both flow forms lose the timeout location. Correcting the timeout clears its refusal. Inline-compose still independently refuses editing a flow-style frontmatter root. | Locate the independent timeout finding in both forms and preserve the inline editing refusal. |
| R18-F2.7 | Darkmatter body reference projection | Put a missing `::file` on line 3 of a prompt reached by an inline task. | The missing transclusion has its own source at 3:1 even though the enclosing task uses flow syntax. | Clean. Keep the position the body-reference reader already proved. |

Claudine's report uses Biscuit File's lexical YAML locator, whose contract intentionally covers block paths. For a referenced YAML file without a recognized suffix the report instead tries to strip a Markdown frontmatter fence, although the sequence loader selected YAML. Use the observed representation to choose the YAML slice. Preserve the exact lexical matches and consult the reusable projected tree for an exact inline token when the lexical lookup has none. Avoid treating the projected tree's nearest-parent fallback as a proven exact value. [Claudine fallback](claudine/cli/src/commands/document_check/positions.rs#L98) · [Sequence source classification](claudine/lib/src/composition/sequence/data.rs#L34) · [Biscuit File block locator](biscuit-file/lib/src/yaml/analyze/locate.rs#L114) · [Simplified Schema flow-position control](simplified-schema/lib/src/positions.rs#L549)

### R18-F3 — Direct formal YAML sequences count the same refusal twice

**Authority (spec).** The collector requires equivalent findings to be deduplicated by subject, authored location, and typed cause. A direct `kind: sequence` YAML file with `prompt: 42` reports the same wrong type in a root schema row and a located task row. Live preflight also tallies two errors for the one edit the author needs to make. [The collector](./spec.md#the-collector) · [Live preflight](./spec.md#a-real-run-uses-the-same-checks)

The defect class is publishing a whole-file validation result before reconciling its overlapping owner and task verdicts. Moving an equivalent formal task list between a direct and a referenced file should preserve one refusal per authored mistake. Adding an independent owner violation should add only its finding. Fixing either field should clear only its own finding.

```yaml
kind: sequence
description: [in progress]
sequence:
  - name: leg
    prompt: 42
```

Run `claudine sequence root.yaml --goose --dry-run --json`. The report contains three errors. The first aggregates both `/description` and `/sequence/0/prompt` without a structured source. The other two reports show the description at 2:14 and the prompt at 5:13. Fixing either value leaves two reports for the remaining value. Fixing both exits 0. With just the bad prompt in the live run, Claudine exits 1 with zero launches and keeps that prompt's original typed refusal as the stop cause.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R18-F3.1 | Direct formal YAML owner and task projection | Use the mixed document above, fix each field independently, then fix both. | The mixed case has three errors and each single-error case has two. The corrected case exits 0. | One located result for each independently invalid field. |
| R18-F3.2 | Direct formal YAML task grammar | Put a number in `prompt`, `with`, `when`, `group`, or `sequence`. Try an empty group list and a null step. Compare an invalid `task` reference and a valid task. | The schema aggregate and task report repeat each of the former failures. The `task: 42` control already reports one task error. | Keep a single task refusal for every equivalent shape verdict and keep the graph's successful controls. |
| R18-F3.3 | Sibling tasks and inline containers in direct formal YAML | Repeat the invalid prompt under separate task names, an inline sequence, and an inline group. | The whole-file report repeats the authored failures already represented under their own task trails. | Preserve distinct occurrences and drop only their equivalent whole-file entries. |
| R18-F3.4 | Direct Markdown and referenced formal sequences | Move the invalid prompt to direct or nested Markdown and to whole root and nested YAML, Markdown, JSON, and JSON5 references. Correct the prompt. | Each referenced and Markdown route emits one task refusal. The corrected formal references exit 0. | Clean. Keep their existing reconciliation and stop boundaries. |
| R18-F3.5 | Selected data, computed rows, and closed external roles | Use a raw or offset list, a whole-value expression, a standalone task, a group leg, and a chosen catalog leg with the same bad prompt. | These routes give each reached invalid value one refusal. The selected-row source issue is covered by R18-F1.3. | Clean for the count. Keep each result with its task and avoid reporting an unselected catalog entry. |
| R18-F3.6 | Independent constraints, strict-only verdicts, and shared keys | Give the direct owner a two-step minimum and a single task with a bad prompt. Separately use a numeric `description` and a removed `setup: null` key. | The minimum adds its own located error beside the existing duplicate prompt rows. The numeric description gets one strict error without a structured source. The removed key gets one shared refusal. Correcting the independent list and its task exits 0. | Keep the minimum and the strict-only verdict, locate them at their fields, and preserve shared-key deduplication. |
| R18-F3.7 | Failed live report | Run the direct formal YAML with just the numeric prompt. | The live report says there are two errors. The command exits 1, launches nothing, and reports the original prompt refusal as its stop cause. | Report one finding and keep the original typed stop cause and zero launches. |
| R18-F3.8 | Loop caps in direct formal YAML | Compare `max: 0` and `max: 1` at the root, in an inline sequence, and in an inline group. | The root gives one cap refusal. The nested sequence and group give a schema row and a parser row for the one cap. All three corrected variants exit 0. | Keep one cap refusal for each authored `max`, including those inside the direct formal document. |

Claudine already has the structured violation list on the formal YAML result. The recovering walk adds it to the root's early failures, which the CLI publishes before its schema and task reconciliation. Use the existing structured comparison on those violations before publishing the report. Preserve a strict-only constraint that has no equivalent in the task or owner verdicts, and leave live cause selection in its existing order. [Formal YAML validation](claudine/lib/src/composition/sequence/mod.rs#L173) · [Recovering path](claudine/lib/src/composition/sequence/preflight/check.rs#L1337) · [Root report order](claudine/cli/src/commands/document_check/tasks.rs#L453) · [Owner reconciliation](claudine/cli/src/commands/document_check/tasks.rs#L725)

## Blocked Findings

None.

## Recurrence

- **R18-F1** is a newly found sibling of review-1.md's R1-F10, which repaired missing authored positions on sequence failures. Review-16.md's R16-F1.S8 retained literal bracket-bearing keys in shared key findings. Review-17.md's R17-F2.S4 covered ordinary lexical fallback positions while changing how they are prepared. Those checks missed the consumers that resolve a selected row's effective fields after an offset or operator. The sweep above covers list admission, reference failures, typed parser refusals, selection advice, launch settings, task anchors, schema keys, and live publication.
- **R18-F2** is a newly found sibling of the source-location class in review-1.md's R1-F10 and the fallback coverage in review-17.md's R17-F2.S4. The previous checks exercised normal block layouts and JSON-family values. The missing cases were equivalent inline YAML and extensionless references, where a captured parse could locate the value but the report chooses a block-only or empty slice. Keep the repair bounded to exact locations from the admitted source.
- **R18-F3** is a newly found sibling of review-9.md's R9-F2, which reconciled overlapping owner and task-item verdicts, and review-8.md's R8-F4, which reconciled equivalent findings from repeated root checks. Review-10.md's R10-F3 matched loop-cap evidence, and review-16.md's R16-F1.S3 covered key verdicts in formal-file aggregates. The missed branch is the direct formal YAML validator's early failure list for shape, cap, and owner problems. The referenced, computed, and closed-role controls cover the other graph and owner publication paths.

## Input Robustness Matrix

The changed location readers should preserve the sequence graph's admitted result. Invalid document syntax or invalid required shapes produce a located refusal where the loader can prove a position, and dispatch no task from the refused input. Recoverable invalid rows do not prevent checking independent siblings with known boundaries. This review's exceptions concern the projection of the place in the source, as detailed above.

| Shared loader or validator | Valid controls and defined exceptions | Malformed shapes and public evidence |
| --- | --- | --- |
| YAML data and Markdown frontmatter | Normal block and inline mappings and sequences, admitted frontmatter delimiters, blank lines, and extensionless YAML references. R18-F2 affects downstream fallback positions. | The public graph covers duplicate keys, trailing syntax, and invalid frontmatter, with an available position retained. A second YAML document is refused even when no parser location is available. |
| JSON and JSON5 | Both extensions use the JSON5 sequence reader. Valid JSON, JSON5 comments and trailing commas, and compact and multiline output retain the corresponding key and value positions. | The public graph tests duplicate keys and trailing or invalid syntax. Whole and selected CLI controls exercise the admitted result. |
| JSONL and NDJSON | Blank physical lines do not consume a row. Claudine's admitted whitespace rules govern its record offsets, including NBSP. | The shared graph loader refuses duplicate keys and malformed records and locates them in the physical source line. A selected CLI warning after a blank line verifies report wiring. |
| Sequence list, group, task, and role selection | An explicit empty sequence is a no-op. Omitted optional fields take the grammar's defaults. Selected foreign lists have their own normalization rules. An empty `with: {}` is an explicit empty overlay. An unselected catalog entry stays outside CLI occurrence findings. | Public graph cases separate absent, null, wrong scalar, and invalid element shapes. Malformed list rows and group legs retain their task positions. Explicit null and populated removed keys keep the replacement. The new selected source probes separate an invalid scalar from the corrected string without dispatching a provider. |

I checked the changed readers for defaults on required fields, optional values that collapse null into absence, and string filtering or ignored errors on load-bearing values. The JSON-family record scan skips only blank lines. Catalog name indexing filters to string names only after the required catalog kind and `groups:` list are checked, and a missing match produces a lookup failure. The new location defects occur after the loaders have decided the input. [Public sequence graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Sequence loaders](claudine/lib/src/composition/sequence/data.rs) · [Catalog lookup](claudine/lib/src/composition/sequence/preflight/mod.rs#L3839)

## Verification

| User-facing requirements | Tier and evidence |
| --- | --- |
| Sequence, compose, and inline-compose rehearsal, continued previews, exit codes, usage, and streams | Level 1 CLI snapshots, fixture launches, and direct commands with parsed JSON. The fleet cases and independent root findings exercise report order and recovery. [Claudine report tests](claudine/cli/tests/l1/dry_run_check.rs) · [Root checks](claudine/cli/tests/l1/dry_run_root_independent.rs) |
| Passivity, allowed reads, provider and input eligibility, and repeated source observations | Level 1 provider and command markers, loopback request counts, policy and launch-value fixtures, and source preparation counters. Level 2 detached tmux evidence from review 17 verifies the terminal shell-approval boundary. [Read and approval tests](claudine/cli/tests/l1/dry_run_network_approval.rs) · [Review 17 outcome](./review-17.md#outcome) |
| Live preflight stop order, typed identity, retry, and effects that only happen at the task's turn | Level 1 live fixtures and captured lifecycle and persisted results, plus the mapped-reference live probe above. Level 2 detached tmux captures in reviews 14 and 17 exercise terminal retry and refusal presentation. [Preflight baselines](claudine/cli/tests/l1/sequence_preflight_baselines.rs) · [Lifecycle identity](claudine/cli/tests/l1/lifecycle_wrapper_identity.rs) · [Review 14 verification](./review-14.md#verification) |
| Shared code, hints, source positions, editor parity, and compatible Darkmatter output | Level 1 shared fixtures, editor protocol tests covering UTF-8 and UTF-16 with LF and CRLF, locator tests, and legacy and combined report snapshots. The new defects concern two fallback paths outside the passing shared-key position probes. [Editor parity](darkmatter/dmls/tests/l1/claudine_schema_key_parity.rs) · [Combined report](darkmatter/cli/tests/l1/compose_combined_report.rs) · [Legacy snapshots](darkmatter/cli/tests/l1/reference_report_baselines.rs) |
| Terminal color, links, widths, and stderr presentation | Level 2 detached tmux captures recorded in review 17, including redirected stdout and narrow panes for Darkmatter. The spec has no dependence on how an emulator encodes a physical keypress. [Review 17 terminal captures](./review-17.md#outcome) |

The Linux Level 1 runs passed for Claudine (15,337 tests), Darkmatter (18,612), Simplified Schema (2,661 default and 2,237 minimal), and Biscuit File (1,350 default and six minimal). No test reached five seconds. The Claudine run included all 154 schema-occurrence cases and 20 shared-observation cases. The focused Claudine preflight baseline run passed all 16 tests. The shipped CLI probes used fresh temporary workspaces, an isolated configuration, and a fake provider with a launch marker.

## Implementation Record Correction

Updated the Rehost Document Check entry to describe the observed Markdown role validation, and dated the correction with the shipped CLI and editor evidence. [Implementation log](./implementation-log.md#2026-11-29-review-18-correction)

## Repair and verification scope

Trace each report back to the decision that supplies its source and each formal verdict forward to publication. A selected task must point to the operand the author can edit. Equivalent admitted YAML layouts must locate the same field. A formal document with two independent invalid fields must yield two findings, then one, then zero as the fields are corrected. Preserve the original live stop cause. Review 19 should inventory those routes independently and test an equivalent representation outside the repair examples.

## Repair

### Finding Ledger

| R18 instance | Result | Implementation or control evidence |
| --- | --- | --- |
| F1.1–2 | Fixed | Selected references use the typed path to the source row and the operator operand. Root and nested `prompt`, `task`, `group`, and `sequence` probes place mapped missing references at 4:16 in the data file. The directly authored and corrected controls retain their respective positions and success. Missing prompt probes also exercised all six source formats. |
| F1.3–4 | Fixed | Parser errors resolve both the execution address and the selected-row address. Numeric mapped prompts and overlays point into the data file. The bad mapped guard points to 5:16, the provider/model advice points to the replacement keys at 5:5, and the nested timeout points to 7:16. |
| F1.5 | Fixed | Source offsets retain literal mapping keys before list admission. The scalar under `"batch[0]"` reports 1:13. After admission, a typed row path distinguishes literal keys from list indices. |
| F1.6–7 | Verified controls | Multiple executables and a bodyless row retain task anchors. Ordinary retained and consumed key cases use the existing edit eligibility decision. These controls concern keys on the selected row. |
| F1.8 | Fixed | JSON, human rehearsal and live refusal all identify the supplier. The mapped live refusal exits 1 without dispatch. Correcting the supplier launches the fixture provider once. The computed row has no authored value location. |
| F2.1–3 | Fixed | Each observed source retains its admitted representation. Block and flow task, group, selected catalog, formal sequence and raw-list inputs locate the missing reference. Extensionless inputs use their YAML source. Correcting the reference clears each refusal. |
| F2.4–5 | Verified controls | The JSON-family index and parser-supplied coordinates retain precedence. The schema projection offers exact token lookup for YAML fallback. A missing child has no exact token. The inline key remains at 2:72 and the live flow reference at 2:32. |
| F2.6–7 | Fixed and verified | A flow timeout points to 2:25 for compose and 2:51 for inline-compose. Correcting the timeout clears it. The independent inline editing refusal persists. A body transclusion in an inline task retains its own location at 3:1. |
| F3.1–3 | Fixed | Direct strict schema problems pass through owner and child reconciliation. The mixed description/prompt example reports two errors, one after either edit, and zero after both. Separate sibling tasks retain both errors. A nested invalid group leg or sequence member reports once. |
| F3.4–5 | Verified controls | Equivalent referenced formal documents, direct Markdown, selected data and closed external roles retain one task refusal. The recovered computed row retains its task without inventing a source field. |
| F3.6 | Fixed | Numeric description remains a strict-only refusal at 2:14. A one-item list violating a declared two-item minimum still has its own finding alongside the malformed task. Removed keys keep their shared code. |
| F3.7–8 | Fixed | Live preflight reports one error, returns the original typed stop and launches nothing. Zero caps at root, nested sequence and group each yield one error. Changing each cap to one clears it. |

The CLI regression cases exercise the public command with corrections to the supplier and to each independent field. Simplified Schema also tests exact key and value offsets, absent keys, and an alias whose expanded child has no authored token. The subsequent review records the separate verification pass and its readiness decision.

Existing CLI tests caught three regressions during repair. A whole-setting guard refusal and a minimum-length verdict on a list now point to their declaring keys. The input checker also retains the root's missing-sequence failure, so it reports the missing list once while still checking an independent body inclusion. All three cases passed with their existing assertions. [Review 19 verification](./review-19.md#verification)
