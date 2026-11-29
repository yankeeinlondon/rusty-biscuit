---
$schema: feature-review.yaml
ready: false
findings:
  - id: R19-F1
    priority: high
    description: Selected-row operators can hide schema findings on intact child keys
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex
recurrence: true
created: "2026-11-29T06:06:50+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: false
description: Verification of the review 18 repairs and a comparison of directly authored and mapped containers
feature: 2026-11-22-better-errors-and-dry-run/review-19.md
previous: 2026-11-22-better-errors-and-dry-run/review-18.md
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
