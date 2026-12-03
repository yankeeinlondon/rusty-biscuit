---
$schema: feature-review.yaml
ready: false
findings:
  - id: R19-F1
    priority: high
    description: Selected-row operators can hide schema findings on intact child keys
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex
recurrence: true
created: "2026-11-29T06:06:50+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: Verification of the review 18 repairs and a comparison of directly authored and mapped containers
feature: 2026-11-22-better-errors-and-dry-run/review-19.md
previous: 2026-11-22-better-errors-and-dry-run/review-18.md
next: 2026-11-22-better-errors-and-dry-run/review-20.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-29T06:49:04+00:00"
---

# Review 19 — Better errors and a diagnostic dry run

**One high finding blocks readiness.** A selected inline sequence can pass dry run with a misspelled child field that receives a warning in the directly authored equivalent. No author ruling is needed.

## Previous Finding Verification

| Finding | Required instances | Outcome | Verification and limits |
| --- | --- | --- | --- |
| R18-F1, selected row source | .1–.8 | Verified fixed for the reported instances | Reference, parser, selection advice and overlay consumers now identify the supplier. An additional test moved a whole group through `map(incoming, group)` under the literal YAML key `"01"`. With CRLF and a non-ASCII character before the missing reference, the report named column 110 of the extensionless data file. Editing that operand alone cleared the error. R19-F1 concerns whether the schema finding is emitted at all. |
| R18-F2, YAML fallback | .1–.7 | Verified fixed | Block and flow YAML, Markdown frontmatter and extensionless sources retain their positions across referenced roles. A flow timeout appears at 2:25 in compose and 2:51 in inline-compose. The existing inline-edit refusal stays independent. The exact-token API also rejects an absent key and an alias-expanded descendant. |
| R18-F3, direct formal YAML duplicates | .1–.8 | Verified fixed | A new direct YAML probe combined a strict-only numeric description with a numeric prompt inside an inline group leg. The mixed case reported two errors at 2:14 and 3:63. Fixing either one left only the other. Fixing both exited 0. The live bad-leg probe exited 1 with one error, the original stop cause and no provider launch. |

## Unblocked Findings

### R19-F1 — Selected-row operators hide schema findings on intact child keys

The spec assigns unknown, removed and near-miss keys to Simplified Schema. An opted-in sequence step accepts an unrecognized data field and warns when there is a unique close candidate. That warning changes the rehearsal exit code. The same child step must get that verdict wherever its containing list was written. [Dry-run exit status](./spec.md#exit-status) · [Suggestions for accepted step data](./spec.md#suggestions-for-accepted-step-data)

Use a directory with a resolvable Goose executable on `PATH`. The probes used a local executable that recorded every launch. Create `ok.md` with a one-line prompt and give `root.md` the following frontmatter.

```yaml
---
sequence: './rows::map(incoming, sequence)'
---
```

Write this YAML list to the extensionless file `rows`.

```yaml
- name: outer
  incoming: [{name: leg, prompt: ./ok.md, wth: {}}]
```

`claudine sequence root.md --goose --dry-run --json` exits **0** with no warning. Rename `incoming` to `sequence` and remove the operator. The same command now exits **2** with `dm.schema.near_miss_key` at the child's `wth`. In both representations, changing `wth` to `with` gives a clean report.

| Instance | Control | Compared route | Expected |
| --- | --- | --- | --- |
| R19-F1.1, open sequence child with `wth` | Shared near-miss warning, exit 2 | Warning disappears, exit 0 | Located warning in both |
| R19-F1.2, closed group leg with `wth` | `dm.schema.unknown_key` | `composition.failed` from the parser | One shared unknown-key finding at the authored key |
| R19-F1.3, removed `setup: null` on a sequence child or group leg | `dm.schema.removed_key` in the data file | `composition.lifecycle_invalid` points at the selector in the root document | One shared removal at the child key, preserving the live parser's typed refusal |
| R19-F1.4, valid child `with: {}` | Clean for both roles | Clean for both roles | Clean |
| R19-F1.5, missing prompt inside the moved group | Missing-reference finding | Correct data file, value position and correction | Preserve the repaired reference lookup |
| R19-F1.6, identity map on a sequence with a child typo | Shared near-miss warning, exit 2 | `map(sequence, sequence)` keeps the entire value and still exits 0 | Same warning and exit status |
| R19-F1.7, template reads a sibling of the typo | `template(alias)` and `name(alias)` warn at the child key, exit 2 | `template(sequence[0].name)` exits 0 with `wth` and with `with`, although the child name survives either spelling | Warn on `wth` when the expression reads only the sibling name |
| R19-F1.8, template reads the typo itself | `template(sequence[0].wth.label)` reads `wth: {label: child}` and exits 0 | Changing only the key to `with` invalidates the computed name and exits 2 | Keep advice suppressed when the proposed edit would break the expression |

A JSON copy of the failing sequence also exited 0. Mapping an unrelated field on the same YAML row preserved the warning at 3:45. When the typo appeared only in an overwritten destination and the incoming child was valid, the report correctly exited 0. These controls isolate the decision to report a key under the operator's destination.

The live group with `setup: null` stopped before launch in both representations. Both runs preserved the original parser stop cause naming the data file. In the mapped case, the preceding report attributed the error to `root.md`, so the two parts of the same live refusal pointed the author to different files.

The bypass is in `selected_key_rows`. The schema judges the effective item. Then `selected_key_survives` rejects a descendant whose first path segment is the map destination, and the following membership check looks for that same effective path in the original row. A moved container still has authored children beneath the source operand. The template branch also uses only the first segment to decide whether a proposed rename touches a read. It treats reads of `sequence[0].name` and `sequence[0].wth.label` alike. The closed-role parser can still reject an unknown key. The open-step parser accepts data keys, so it provides no fallback warning. [Shared-key projection](claudine/cli/src/commands/document_check/keys.rs)

## Repair scope for R19-F1

Treat R19-F1.1–.8 as one repair. The schema decides what a child key means on the effective task. The file and path of the value that supplied that task determine where an author can edit it. Keep the task occurrence alongside that authored path through key eligibility, original-row lookup, source location and reconciliation with the parser. Reuse the supplier rule already used by task-field diagnostics. The resulting report should contain one schema finding for each affected occurrence, at the child key in the supplying file. [Selected-key checks](claudine/cli/src/commands/document_check/keys.rs) · [Task-field location and parser reconciliation](claudine/cli/src/commands/document_check/tasks.rs)

For template advice, check whether changing the spelling would affect a read of the original key **or the proposed replacement**. The expression API retains the literal index and following selectors in `StaticAccessRead.steps`. Its `static_path()` summary ends at the first index, so both expressions in R19-F1.7–.8 summarize to `sequence`. Use the structured read to distinguish them. Preserve the existing protection for whole-object and dynamic reads that could observe the edit. [Expression read representation](darkmatter/lib/src/markdown/compose/expression/absence.rs)

Use the eight instance rows above as the repair ledger. Extend the public CLI occurrence tests with failing examples and their one-edit controls. For a reported key, check its code, count, source file and location, task occurrence, and exit status. For the live removal, check that the shared report names the authored key, the original parser refusal remains the stop cause, and the provider launch count is zero. [CLI occurrence tests](claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs)

## Independent check for review 20

After verifying the eight rows, exercise one equivalent representation outside the repair fixtures. For example, use a nested reference to a JSON row containing **both** the incoming sequence and an overwritten destination. Put the same misspelling in both, run the CLI, then correct each copy separately. Expect one warning on the incoming child. Editing the overwritten child alone must preserve that warning. Editing the incoming child alone must clear it, even while the overwritten child still contains the typo. This checks key eligibility, location and occurrence together. If another route disagrees, identify the first consumer that chose the wrong path and group its affected cases under the same cause.

## Blocked Findings

None.

## Recurrence

This is a sibling of R16-F1's selected-key edit eligibility and R18-F1's supplier attribution. R18 verified retained and consumed keys on a selected row, including a literal offset. Its general field locator now handles a missing file inside a mapped group. The separate schema-key filter makes a different decision about children of that same group. One repair and an independent recheck of that filter are warranted.

## Verification

On Linux, all 15,345 selected Claudine Level 1 tests passed across two runs. The first supplied 7,583 passing library and catalog results. After the CLI corrections, the remaining 7,762 tests ran together and passed, including all 162 schema-key occurrence cases. Simplified Schema passed 2,662 default-feature and 2,238 minimal-feature tests. Both areas passed lint. The public-command probes above used isolated workspaces and a provider launch marker. They cover behavior beyond the committed regression cases. The most recent detached terminal evidence is recorded in [review 17](./review-17.md#outcome).

## Repair

> **started at:** 2026-11-29T06:49:04+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R19-F1 | Effective task keys lose their authored supplier or are treated as read by an operator based on an enclosing path alone, which hides valid schema findings and misattributes refusals. | fixed | The shared schema verdict now reaches the supplying authored key through eligibility, location, task ownership, and typed parser reconciliation. The direct and mapped controls agree on severity and exit status. |
| R19-F1.1 | A moved open sequence child with `wth` yields one located near-miss warning and exit 2 like the direct control. | fixed | The direct and moved sequence controls each report one near miss at `rows:6:7` under the child. Changing only `wth` to `with` gives exit 0. |
| R19-F1.2 | A moved closed group leg with `wth` yields one located schema unknown-key error. | fixed | The direct and moved group legs each report one `dm.schema.unknown_key` at `rows:6:9` under `leg`. The independent mapped probe also found exactly one error at that key. |
| R19-F1.3 | A moved sequence child or group leg with `setup: null` yields one removal at the supplying key. Live preflight retains its typed stop cause and launches nothing. | fixed | All four direct and mapped child shapes report one removal at `rows:5:7` or `rows:6:9`. Removing `setup` clears it. The independent live probe exited 1 with a single report finding at `rows:6:9`, preserved the typed `composition.lifecycle_invalid` stop for `setup` in `rows`, and recorded zero launches. |
| R19-F1.4 | Valid child `with: {}` in either role gives a clean report. | clean | The four direct and mapped `with: {}` controls for sequence and group children each produce zero warnings or errors and exit 0. |
| R19-F1.5 | The missing prompt in a moved group still locates the authored value and suggests the correction. | clean | The moved CRLF group probe with a non-ASCII prefix reports only the missing-document finding at `rows:2:70` with an `ok.md` suggestion. Correcting the reference produces no finding, exit 0. |
| R19-F1.6 | Identity `map(sequence, sequence)` preserves the child's warning and its exit status. | fixed | The identity-map case reports one warning at `rows:6:7` in the same task trail as the direct list, then exits 0 after correcting the key. |
| R19-F1.7 | `name(alias)`, `template(alias)`, and `template(sequence[0].name)` allow advice on a sibling child key. | fixed | The alias operators and sibling-index templates each report one located warning, exit 2, and clear after the rename. Independent bare, `fm`-qualified, and quoted sibling forms agree. |
| R19-F1.8 | `template(sequence[0].wth.label)` suppresses advice that would break the expression. | clean | A direct read of `sequence[0].wth.label` still gets no advice and exits 0. Altering only the authored key leaves one empty-name error and exit 2. |
| R19-F1.S1 | Effective schema verdicts, original-row membership, and key positions share the operator's authored supplier rule. Unrelated maps retain eligible keys, and overwritten destinations never supply rows. | fixed | Key eligibility, authored-object membership, task-field location, and descendant traversal all use `SourceOperator::source_field`. Effective schema placement stays intact. The unrelated-map case retains the warning, and the independent overwritten-source mutations prove selection and location. |
| R19-F1.S2 | The selected occurrence owns its authored trail and source, including nested selections, repeated use, and literal offsets. | fixed | An independent nested selection used the same JSON row twice. Each occurrence reported the key at 4:53 with `batches[0].01[0].wth` in its own trail. Correcting the supplying copy cleared both warnings. The first focused run exposed an overly qualified test expectation for a nested host frame. The corrected relative-frame assertion passed in isolation in 2.422 s and in both broader runs. |
| R19-F1.S3 | Parser reconciliation matches the same file, key, code, authored owner, and occurrence. Preserve independent parse errors alongside the shared refusal and keep live error selection intact. | fixed | Parser reconciliation uses the task-field supplier, code, key, and occurrence. An independent mapped group with both a removal and a different leg's missing prompt reports exactly two errors at 4:42 and 5:33. Correcting either leaves only the other. The existing distinct-occurrence and formal-aggregate controls passed. |
| R19-F1.S4 | Template advice protects both rename endpoints and all whole-object and dynamic reads that can observe the edit. | fixed | Structured read comparisons cover exact sibling and candidate reads, quoted keys, signed and computed indices, and object reads. The eleven independent template variants verified one warning for each unrelated read and zero for reads that can observe the edit. |
| R19-F1.S5 | Earlier selected-key eligibility and supplier cases still protect consumed top-level keys, generated names, task references, parser fields, overlays, provider advice, and literal offsets. | clean | All 162 earlier occurrence cases and three ownership tests passed. Replayed the four mapped reference refusals at 4:16, the literal-offset guard at 5:16, provider/model advice at 5:5, and the mapped timeout at 7:16. The controls each clear their finding. |
| R19-F1.S6 | In an independent nested JSON selection with a typo in both source and destination, only the incoming child gets a warning. Editing the overwritten child keeps it; editing the incoming child clears it. | fixed | The independent JSON probe changed from 0/0/0 to 2/2/0. Both warnings named `records.json:4:59`, the supplied child, and `batches[0].incoming[0].wth`. Neither overwritten copy produced a warning. No dry run launched. |
| R19-F1.S7 | The validator publishes the actual unique candidate as structured evidence. Template rename eligibility uses that candidate while preserving the rendered hint and keeping unrelated missing reads independent. | fixed | Simplified Schema's unique-candidate test asserts typed `prompt` evidence and the existing rendered hint. Claudine uses that same candidate for template safety. `template(when || alias)` warns for `wth → with`, then clears. Carrying the schema's candidate avoids parsing hints or ranking keys a second time. |
| R19-F1.S8 | A rename cannot reuse a spelling already occupied by a consumed operator operand in the authored object. | fixed | The independent `map(with, alias)` probe changed from exit 2 to 0. The unrelated `map(angle, alias)` still reported one `wth → with` warning, exit 2. Neither run launched. |
| R19-F1.S9 | Group-object grammar refusals within a mapped operand reconcile on the supplying object, even when the parser reports them on the enclosing step. | fixed | The mapped group-level removal test and independent CLI both report exactly one shared `execution` removal at `rows:3:5` on `[0].incoming.execution`. Correcting the group key clears it. |

### Outcome

**complete** in 36m 31s.

Parent findings total 1 = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All finding IDs are closed.

- `just test` in `claudine/` passed all 15,371 selected L1 tests. Nextest excluded 16 other tests. No selected test reached 5 seconds.
- `just test` in `simplified-schema/` passed 2,662 default-feature tests and 2,238 minimal-feature tests. No selected test reached 5 seconds.
- `just lint` passed in both areas. The default `just _build claudine-cli "Claudine CLI"` and Simplified Schema's `just build` passed.
- `cargo nextest run -p darkmatter -p darkmatter-lsp --test l1 -E 'test(schema_language_ownership_guard) | test(effective_schema_layering) | test(schema_key_findings::) | test(schema_key_diagnostics::) | test(claudine_schema_key_parity::)'` passed all 29 selected tests.
- `just check-tier-coverage claudine simplified-schema` found zero stranded tests. `just publish-skills` passed and installed the updated caller skill.
- The independent CLI probes passed on Linux. The default CLI build reproduced the same three JSON results. `git diff --check` passed.
