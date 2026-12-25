---
$schema: feature-review.yaml
ready: false
findings:
  - id: R14-F1
    priority: high
    description: Write-back collision guidance suggests an unsupported group mode
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: false
created: "2026-11-28T21:28:12+00:00"
spec: 2026-11-22-better-errors-and-dry-run/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-better-errors-and-dry-run/spec.md`"
feature: 2026-11-22-better-errors-and-dry-run/review-14.md
previous: 2026-11-22-better-errors-and-dry-run/review-13.md
implemented-by: codex/gpt-6.2-sol
repaired-on: "2026-11-28T21:39:13+00:00"
next: 2026-11-22-better-errors-and-dry-run/review-15.md
---

# Review 14 — Better errors and a diagnostic dry run

The feature needs one more repair. Review 13's graph admission and failure selection are verified fixed. The collision report still directs authors who need to reuse a file to run the group sequentially. The accepted way to express that work is a `sequence:`.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R13-F1 — Rejected tasks can establish a live write-back conflict | R13-F1.1–.10 and R13-F1.S1–S8 | **verified fixed** | The paired CLI probes, 432 preflight library tests, 162 targeted CLI tests, and detached tmux retry cover the ledger instances below. [Review 13 repair ledger](./review-13.md#finding-ledger) | None. R14-F1 concerns the hint on an established collision. |

Earlier verification tables close the carried findings. The prior reviews contain no author rulings. [Earlier carried findings](./review-7.md#previous-finding-verification) · [Root preflight verification](./review-9.md#previous-finding-verification) · [Order and terminal color verification](./review-13.md#previous-finding-verification)

| Ledger instance | Verification evidence |
| --- | --- |
| R13-F1.1 | Fresh CLI pairs changed capacity from zero to one, used YAML's empty null, swapped a reserved group variable for an ordinary variable, and repaired an invalid lifecycle shape. The refused writers contribute no collision. The public builders exercised omission, explicit null, positive capacity and the invalid numeric, string, boolean and collection shapes. |
| R13-F1.2 | CLI pairs covered missing, null, numeric, empty and whitespace-only leg names. Reversing two duplicate names proved that the admitted first leg can register the target. A unique name restored both collisions. |
| R13-F1.3 | Invalid and valid capacity in an external group and a selected catalog entry gave the same verdicts as the inline group. An unselected entry supplied no witness. The removed `execution` spelling remained a located refusal and retained its live lifecycle cause. |
| R13-F1.4 | CLI pairs reached a refused and an admitted group through a standalone task file, a referenced sequence, an inline sequence and another group's leg. Dry JSON kept the enclosing trails and the independent collision. |
| R13-F1.5 | Missing and malformed `$schema`, missing `$state`, and a row refused by its state schema supplied no registration. Valid declarations and an admitted sibling restored the first collision. An earlier lifecycle-shape refusal kept its priority. |
| R13-F1.6 | Selected data rows, whole root references and typed expression lists had the same cap-zero and cap-one outcomes. The command-output normalizer accepts string items as names, so that branch cannot register a prompt executable. |
| R13-F1.7 | Both public graph builders returned the typed capacity refusal for the invalid cases, including a rejected leg pointing at the other target. They returned the `child.md` collision with admitted capacity. |
| R13-F1.8 | Moving the refusal before, between or after the two groups selected the earliest established cause. Adding a valid writer after the refusal restored the first collision. The CLI asserted exit 1, the `finalize` code, category, disposition and origin, the selected target, and zero provider launches. |
| R13-F1.9 | Alias spelling preserved the same target. Chained, unrelated and absent registrations cleared the first candidate. The discovery failures and invalid loop-cap controls retained their earlier boundaries. |
| R13-F1.10 | The recorded full L1 run and the focused rerun covered group refresh and both root retry registration orders. The fresh tmux capture verified that the retry launched with its refreshed mode and permission. |
| R13-F1.S1 | The JSON cases asserted one row per proven target in each group. The overlapping nested groups kept their own conflicting pairs. Refused registrations left only the independent conflict. |
| R13-F1.S2 | The graph-refusal ordering, expression, selected-row and referenced-owner template cases passed. A valid writer after a refusal can establish an earlier candidate. The refusal remains primary when no earlier candidate is supported. |
| R13-F1.S3 | The Level 1 public loader tests retained authored positions for mixed and all-invalid rows, kept equivalent accepted syntax, and rejected invalid documents in each loader family. |
| R13-F1.S4 | The CLI failed-`start` case retained the refusal and the independent collision. The public cached-prompt cycle case refused the recursive occurrence and admitted its distinct sibling. |
| R13-F1.S5 | Two occurrences of a selected group whose catalog owner used a removed binding each reported their refusal and contributed no collision. Replacing the binding with literal text yielded one `child.md` collision in dry JSON and as the live cause. |
| R13-F1.S6 | The source-effects CLI test observed the root shell probe and no post-refusal probe. A later eligible registration still established the earlier collision. The recovery code retains the captured invocation and source contexts. |
| R13-F1.S7 | The public dry check chose chained mode after a refused container and inline mode after an admitted writer. The paired body-mode tests also checked explicit prompts and the selected-body preview. |
| R13-F1.S8 | The public root and nested tests preserved the authored position after a refused row. An approval-time shell placeholder that requires first position was refused. Removing the preceding row admitted the command and let its container establish the inline mode. |

[CLI admission, ordering and retry cases](claudine/cli/tests/l1/dry_run_body_mode.rs) · [Public preflight graph cases](claudine/lib/src/composition/sequence/preflight/tests.rs) · [Public recovering graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) · [Shell probe test](claudine/cli/tests/l1/dry_run_source_effects.rs#L179) · [Terminal retry test](claudine/cli/tests/level2/level2_lifecycle_control.rs#L1785)

## Unblocked Findings

### R14-F1 — Write-back collision guidance suggests an unsupported group mode

**Authority (spec).** The error-message standard requires “one concrete next step in the hint.” The spec's removed-spellings rules direct authors to a nested sequence for ordered work. The collision report offers “run the group sequentially” to an author who needs both tasks to write the same file. Adding `max_parallel: 1` leaves the collision in place, and `execution: serial` produces a removed-key error. [Error-message standard](./spec.md#the-error-message-standard) · [Removed spellings](./spec.md#removed-spellings) · [Ordered work](claudine/docs/topics/flow-control/sequences.md#ordered-work)

The defect class is a diagnostic recommending an execution mode its construct cannot express. Equivalent reference spellings should preserve the collision and its actionable remedy. Giving the two writers distinct targets or making them ordered steps should clear the collision. The Claudine library's [sequence error renderer](claudine/lib/src/composition/error/render/sequence.rs#L301) supplies the same remedy to the error block and to the diagnostic record used by the three CLI reports.

The probe starts with two group legs, each a `prompt:` task for the same inline-compose document. The document represents a file the author wants to revise twice. Each failing live case exited 1 with zero provider launches. Each failing dry run exited 2.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R14-F1.1 | Collision report in dry-run JSON and human output | Two explicit writers in an inline group. Rewrite `second.md` as `./second.md` in one leg. | Both forms report one collision. JSON's `hint` and the human report tell the author to run the group sequentially. | Both forms report one collision and identify the supported ordered construct for sharing a target. |
| R14-F1.2 | Live sequence failure report and library error block | Run the same alias pair live and inspect the block's shared hint source. | The live report has the same unsupported alternative. The block uses the same headline-and-hint function as the diagnostic projection. The lifecycle still sees the collision cause. | The live report and block give the same actionable remedy as dry run, with the existing lifecycle cause. |
| R14-F1.3 | Referenced group, selected catalog group and implicit body writers | Move the explicit group to a group file or catalog entry. Separately, use the registered nested body writers from the review 13 fixture. | The three routes retain their collision targets and trails. The human, JSON and live reports repeat the unsupported remedy. | All collision sources use the same valid guidance. |
| R14-F1.4 | Group capacity and retired scheduling spellings | Add `max_parallel: 1` or `execution: serial` to the original group. | The first still reports the collision. The second gives a located removed-key finding whose existing hint correctly points to a nested sequence. | Preserve both verdicts and the correct removed-key hint. The collision hint should point to the same ordered construct. |
| R14-F1.5 | Supported changes at the graph boundary | Give the second leg a different inline target, or put both original writers in an inline `sequence:`. | Both dry runs exit 0 and the live controls reach provider launch. With a fake provider that edits the target, the ordered sequence exited 0 after two launches and kept the second edit. | Both edits clear the collision. Keep these remedies and the collision rule itself. |

Replace the unsupported alternative in the shared hint with a concrete edit. For example, “Give the parallel legs distinct inline-compose targets. To write the same file twice, put the writers in one nested `sequence:`.” A list inside a group leg also lets other independent legs stay parallel. A focused report assertion can check the ordered remedy against the fixture that already checks the collision.

## Blocked Findings

None.

## Recurrence

The earlier collision findings concerned which occurrences establish a write-back claim and when the live graph selects the resulting failure. The new finding concerns the remedy printed after that decision. Review 6's repair of a sequence interactivity hint arose from mismatched launch-mode resolution. The collision hint was a separate renderer arm with a different grammar mistake. [Collision ordering](./review-12.md#r12-f1--parallel-write-back-conflicts-lose-their-preflight-order) · [Task eligibility](./review-13.md#r13-f1--rejected-tasks-can-establish-a-live-write-back-conflict) · [Launch-mode repair](./review-6.md#finding-ledger)

## Input Robustness Matrix

An invalid shape produces a located refusal at its own boundary, runs no task for that refusal, and publishes no effects. Dry runs preserve independently readable siblings. The review checked for defaulted fields, options that merge null with absence, skipped elements and discarded parse errors along the registration paths. The graph's admission checks operate on the authored values and keep the original positions of rejected rows.

| Validator or loader | Exceptions and evidence |
| --- | --- |
| Group capacity, leg name and executable | Omitted, explicit-null and YAML empty-null capacity mean unlimited. Positive integer capacity is accepted. Zero, negative, fractional, numeric-string, boolean, empty string, list and map caps are refused. Leg names must be unique nonblank strings and each leg needs an executable. A good leg remains reachable beside a bad one. The CLI controls prove the same validator is used for inline groups, group files and selected catalog entries. [Public capacity matrix](claudine/lib/src/composition/sequence/preflight/tests.rs#L1127) · [CLI admission matrix](claudine/cli/tests/l1/dry_run_body_mode.rs#L805) |
| Lists, declarations and selected rows | An explicit empty sequence is a no-op. Absence has its own verdict. Authored null and other wrong list shapes are refused. Expression-resolved null follows its existing rule. A sequence row can omit an executable and use its owning document's body. A refused row retains its authored position among admitted rows. A missing or invalid declaration prevents proofs that depend on it. [Public recovering graph cases](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Source formats | Tests shared by each loader cover duplicates and invalid or trailing content. They also cover Markdown frontmatter locations, YAML's single-document boundary, permitted JSON5 comments and trailing commas, and blank JSON Lines rows that preserve later error locations. CLI controls preserve the loaded document's diagnostic trail. [Loader controls](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs#L442) |
| Configuration, permissions, schema properties and loop caps | Declared configuration defaults apply on omission and null, with an empty mapping as a valid control. A malformed selected setting retains its error and leaves dependent checks pending. An omitted loop cap and authorized expression remain supported. Removed fields refuse a value or null. An explicit empty schema collection retains the meaning its declaration assigns. [Configuration and permission wiring](claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs) · [Loop caps](claudine/cli/tests/l1/dry_run_loop_caps.rs) · [Schema validation contract](simplified-schema/lib/tests/l1/validation_contract.rs) |

## Verification

| User-facing requirement | Appropriate level and evidence |
| --- | --- |
| Recover the available tree, keep source positions and task order, continue the preview, honor usage precedence, and render one report on the correct stream | Level 1 public graph tests and spawned CLI fixtures and snapshots cover sequences, direct composition, inline composition, and invalid roots and configurations. [Dry-run CLI contract](claudine/cli/tests/l1/dry_run_check.rs) · [Public graph checks](claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs) |
| Preview passively, keep allowed and deferred reads distinct, and avoid writes, prompts and launches | Level 1 local source counters, loopback requests, marker files, simulated provider launches and task-turn file fixtures. [Shared observations](claudine/cli/tests/l1/dry_run_shared_observations.rs) · [Network policy](claudine/cli/tests/l1/dry_run_network_approval.rs) · [Task-turn writes](claudine/cli/tests/l1/dry_run_task_turn_writes.rs) |
| Preserve provider, model and input verdicts, live ordering and lifecycle identity | Level 1 paired launch checks and live `finalize` baselines assert the selected cause and launch count. Level 2 detached tmux checks the retry in a real terminal. [Launch checks](claudine/cli/tests/l1/dry_run_launch_values.rs) · [Live preflight baselines](claudine/cli/tests/l1/sequence_preflight_baselines.rs) · [Terminal retry](claudine/cli/tests/level2/level2_lifecycle_control.rs#L1785) |
| Preserve shared diagnostic identity, location and editor parity, old Darkmatter output, and usable remedies | Level 1 schema, code, mapping and snapshot guards plus CLI probes check the emitted records and guidance. R14-F1 records a wrong remedy in this contract. Darkmatter's recorded Level 1 run covers pre-composition and legacy reference outputs. [Claudine guards](claudine/cli/tests/l1/error_guards.rs) · [Diagnostic detail conformance](claudine/lib/tests/l1/diagnostic_detail_conformance.rs) · [Legacy report baselines](darkmatter/cli/tests/l1/reference_report_baselines.rs) |
| Render real-terminal colors, links, wrapping and task streams | Level 2 detached tmux reran the Claudine stream and retry captures. Review 13 recorded detached tmux and headless WezTerm proof for Darkmatter colors, widths, OSC 8 and plain output. The spec makes no OS-keyboard promise requiring Level 3. [Claudine stream captures](claudine/cli/tests/level2/level2_sequence_task_stream_capture.rs) · [Darkmatter terminal evidence](./review-13.md#previous-finding-verification) |

On Linux, the fresh Level 1 runs passed 432 preflight library tests, 162 focused CLI tests, and 1,946 tests in the broader CLI selection. The canonical recipes recorded zero tests at or above five seconds. The first broad run overlapped with my default-feature tier listing, which relinked the shared CLI path without the fixture instrumentation and caused seven source-open assertions to fail. The sequential reruns restored the fixture build and passed those assertions. The tier listing found zero stranded tests.

The Claudine leg of `just test-l2` passed all 16 selected captures and recorded 16 tmux executions with zero skips. The recipe also sent the filter to the generator package, where it matched zero tests and consequently failed the required-backend check. The selected Claudine captures supply the terminal evidence. The full Claudine and Darkmatter Level 1 runs are recorded in review 13 and its repair ledger. [Review 13 verification](./review-13.md#verification) · [Repair outcome](./review-13.md#outcome)

## Repair

> **started at:** 2026-11-28T21:39:13+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R14-F1 | Write-back collision guidance suggests an unsupported group mode. The defect class is a diagnostic recommending an execution mode its construct cannot express. | fixed | The shared collision hint now gives two concrete edits: distinct inline-compose targets or one nested `sequence:` for the same target. The sequence docs give the same guidance. One renderer change covers every collision source. |
| R14-F1.1 | Dry-run JSON and human reports each give one collision with actionable guidance for either target spelling. | fixed | The same-spelling and alias CLI tests each assert dry exit 2, exactly one collision, and the full remedy in JSON and plain stderr. The alias test failed against the original hint. |
| R14-F1.2 | The live sequence report and library error block give the shared guidance, and lifecycle failure keeps the typed collision cause. | fixed | Both live spelling cases assert exit 1, no launch, the remedy on stderr, and the original `finalize` cause and target. The public library block test asserts the full shared hint at width 80. |
| R14-F1.3 | Referenced groups, selected catalog groups, and implicit nested body writers keep their collision targets and trails in dry and live reports. | fixed | The group-file, selected-catalog, and implicit-body cases assert the exact dry JSON collision sets and trails, including the independent second target. The live report uses its shared human renderer and prints the same remedy while retaining the selected target. |
| R14-F1.4 | Capacity one retains the collision, and the retired execution key retains its located refusal and nested-sequence hint. | fixed | The capacity-one CLI case still reports one collision with the new remedy. The serial-key control asserts only the removed-key finding at line 6, its nested-sequence guidance and trail, and the existing live lifecycle cause with zero launches. |
| R14-F1.5 | Distinct targets or ordered writers clear the collision and allow live launches. | already fixed | Both dry controls exit 0. Holding capacity at one for deterministic fake edits, changing just one target permits two live launches and two distinct edits. With one nested sequence and a shared target, both live launches succeed and the second body edit persists. |
| R14-F1.S1 | Collision collection and selection use established canonical targets and the existing preflight order. | clean | Preflight deduplicates proven canonical targets per group and retains candidate order. Report projection reads the hint after the graph returns the typed failure. The CLI ordering cases assert both conflicts, each single-conflict control, and the selected lifecycle target when registration changes. |
| R14-F1.S2 | Sibling group grammar renderers and shipped task/group schema advice recommend supported ordered work. | clean | The shipped task and group definitions both point to a nested sequence. The parser takes that replacement from the shipped schema and adds a valid inline-list example only for a serial value. The generic invalid-group hint asks authors to correct the reported shape and introduces no scheduling mode. |
| R14-F1.S3 | Retry and interactivity use their own typed launch conditions and guidance, independent of collision rendering. | clean | Launch blocks dispatch on typed launch refusals and read their own remedy. The collision variant is handled only by the sequence renderer. Retry and launch-mode decisions do not read the collision renderer or its hint. |

### Outcome

**Complete** in 17 minutes and 38 seconds.

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
Open finding and child IDs: none.

- `just test-cli dry_run_body_mode` passed 106 tests and `just test-library write_back` passed 9. Both runs recorded zero tests at or above five seconds.
- `just test` in Claudine passed all 15,162 eligible Level 1 tests, with 16 skipped by nextest and zero tests at or above five seconds.
- `just lint` and `just build` passed in Claudine.
- `just check-tier-coverage claudine` passed with zero stranded tests. Level 1 exercises the changed diagnostic text through both report formats and the library block. This change carries no OS-specific behavior.
- Scoped `git diff --check` passed. The worktree-wide check flagged a pre-existing trailing blank line in `claudine/lib/src/composition/schema/tests.rs:2882`.
