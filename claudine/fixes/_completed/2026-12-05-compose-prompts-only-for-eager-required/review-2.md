---
$schema: feature-review.yaml
ready: false
findings:
  - id: R2-F1
    priority: high
    description: Sequence proof refuses completion checks that initialization or an earlier stop bypasses
    result: fixed
  - id: R2-F2
    priority: high
    description: Sequence prompt checks judge stale values from before initialization writes
    result: fixed
human-review: true
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-14T07:37:26-08:00
spec: 2026-12-05-compose-prompts-only-for-eager-required/spec.md
implemented: true
description: A **fix** review of `2026-12-05-compose-prompts-only-for-eager-required/spec.md`
fix: 2026-12-05-compose-prompts-only-for-eager-required/review-2.md
previous: 2026-12-05-compose-prompts-only-for-eager-required/review-1.md
next: 2026-12-05-compose-prompts-only-for-eager-required/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-14T07:50:32-08:00"
human-review-items:
  - "R2-F2.22: a sequence prompt step now composes from the reread after its own initialize (as compose does), reversing the earlier boundary that delivered the pre-initialize body; the include-must-exist preflight is unchanged"
---

# Review 2

The fix is **not production ready**. The five previous findings' enumerated reproductions and controls are repaired. Two additional high findings remain: the sequence-wide check can refuse an unreachable completion check, and initialization writes can be judged from stale state. Both have a repair within the spec; neither requires an author decision.

## Previous Finding Verification

The required instances below are the child rows of the repair's Finding Ledger in [review 1](./review-1.md), including its eight late additions. There are 89 child rows plus five parent rows, matching its stated total of 94. No earlier review or human ruling exists in this directory. The dispositions in that ledger were treated as claims and checked against code, retained regressions, and the additional reproductions described below.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Completion analysis prunes schema alternatives that start can still select | R1-F1.1–R1-F1.18 | **verified fixed** | The shared analysis now collects written discriminant keys before selecting alternatives. Shared set, active-file mutation, merge, placeholder/null-arm, and no-writer controls pass; live, sequence, dry-run, `md`, and DMLS regressions pass. The remaining listed readers select launch/current-state alternatives rather than making a future-state refusal. | None of the listed instances. |
| R1-F2 — Sequence proof ignores shell writers that run before a prompt is read | R1-F2.1–R1-F2.21 | **verified fixed** | Shell tasks produce unknown effects; root/container/prompt hook summaries use `writes_unknown_files`; serial propagation, parallel isolation, dynamic root rewrites, and body-command tests pass. The explicit parser/executor exclusions remain valid. | A newly found sibling involving the prompt's **own initialization read** is R2-F2. This is additional to the repaired earlier-shell and enclosing-hook cases. |
| R1-F3 — Inherited key presence overrides the winning document placeholder origin | R1-F3.1–R1-F3.17 | **verified fixed** | Public composition, explicit compose/inline tasks, caller-null controls, defaults, nullable arms, dry-run/prevalidation classifiers, and inherited-input agreement pass. Inspected `merge_underlay`'s origin recording and reran the supplied-origin/inherited/merge-order regressions. | None. |
| R1-F4 — Required-property reports lose authored declaration locations | R1-F4.1–R1-F4.19 | **verified fixed** | Findings carry their supporting alternative and declaration site. Live object/union/reference/reference-list reports, warning locations, sequence reports, dry-run related locations, `md` output, and published DMLS ranges pass. Shared projection invariants cover the other listed wrappers. | None. |
| R1-F5 — The sequence-wide barrier excludes nested bodies and root references | R1-F5.1–R1-F5.14 | **verified fixed** | Nested bodies and root whole-file/selection references now participate; the original zero-launch controls pass. Handoff discovery, chain/cycle controls, body masking, caller inputs, and retry-branch wiring were checked. The referenced-root event documentation matches the execution branch. | The newly added handoff traversal has additional control-flow and initialization cases in R2-F1/R2-F2. The original occurrence-exclusion reproductions remain fixed. |

These outcomes close the ledger's specified shapes, rather than asserting that its broad completion claim proves every variant. The new findings below are additional instances, not a partial repair of the original five reproductions.

### Required-instance evidence

Ranges in this table enumerate every child row above. “Invariant” means the production contract rules the reported defect out at that site; agreement between two implementations was not used as proof.

| Required child rows | Checked evidence |
| --- | --- |
| R1-F1.1–R1-F1.3 | `prompt_completion_a_reachable_discriminant_write_keeps_every_arm`: set, active-document mutation, merge, uncertain keys, guarded writes, and passive initialization. |
| R1-F1.4–R1-F1.8 | `required_property_of_an_arm_start_moves_away_from_launches_and_passes_completion`, its dry-run/sequence equivalents, `required_property_schema_validate_keeps_an_arm_a_lifecycle_write_can_select`, and published DMLS `required_property_keeps_an_arm_a_start_write_can_select`. |
| R1-F1.9–R1-F1.11 | Pending-discriminant and fixed-discriminant controls; successful live union transition; admission's remaining-retry test. Invariant: recovery only weakens certainty and does not suppress the write. |
| R1-F1.12–R1-F1.16 | Read the launch-placeholder and file-reference arm selection, current-text DMLS narrowing, final-value SimplifiedSchema judgment, and `CompletionArms::judge_with`. Only the last contributes to this proof; it filters judgments to the property being analyzed. |
| R1-F1.17–R1-F1.18 | Shared and live nullable re-admitted-arm regressions pass. Non-literal arm ambiguity retains alternatives and cannot create a false refusal. The accepted conservative analysis is retained. |
| R1-F2.1–R1-F2.7 | Root, referenced nested sequence, serial group, root-start command, live earlier-writer, and parallel-isolation regressions in `required_property_tests` and `required_property_sequence`. |
| R1-F2.8–R1-F2.9 | Invariant: initialization shell actions and retired task `setup`/`teardown` are rejected before they can execute; their handling was not relaxed by this repair. |
| R1-F2.10–R1-F2.15 | Container entry/completion commands, earlier prompt events, unknown-key root initialization, root/nested body-command regressions, and `lifecycle_created_files`' unknown-writer predicate. `turn_writes` keeps declared files while `Reach::unknown` carries undeclared effects. |
| R1-F2.16–R1-F2.21 | Plain-provider barrier control, live-frontmatter-only compose contract, non-returning prep state, side-effect admission, proxy unknown-writer predicate, and parallel-leg isolation. Kept the spec's explicit parallel isolation and the earlier review's plain-provider assumption. |
| R1-F3.1–R1-F3.8 | `prompt_launch_placeholders`, both sequence expression-over-inherited-state tests, direct expression control, nullable/default tests, and caller-null refusal tests. |
| R1-F3.9–R1-F3.13 | All six `schema::tests::placeholder_origin` tests, document-null versus `with`-null occurrence test, root-body setter-null test, and child-input agreement. |
| R1-F3.14 | Read `merge_underlay` recording the winning null supplier. The supplied-value-origin, inherited-frontmatter, data-origin, and frontmatter-merge-order modules pass: 47 tests. |
| R1-F3.15–R1-F3.17 | Invariant: passive views have no inherited caller layer; `md` excludes its explicit assignments. Status classification has no inherited layer. The separate pending launch-control preview does not decide null ownership. |
| R1-F4.1–R1-F4.3 | Live refusal/warning declaration tests and sequence barrier location test pass. Prep refusals in this review also render `needs.md:3` and the marked declaration. Wrappers preserve the same captured classified occurrence. |
| R1-F4.4–R1-F4.11 | Dry-run object/reference/union controls, `md` local/reference/union location tests, and published DMLS object/reference/union diagnostics pass. |
| R1-F4.12–R1-F4.13 | Shared finding-site test covers four shapes; `PromptAdmission` and `completion_refusal` retain that finding, rather than reconstructing an unlocated detail. |
| R1-F4.14–R1-F4.15 | Invariant: the renderer selects the classified occurrence before its legacy file-only fallback; legacy detail does not claim to carry locations. |
| R1-F4.16–R1-F4.19 | Dry-run reference-list/referenced-union tests, DMLS reference-list/referenced-union tests, and `md` referenced-union related-location test pass. |
| R1-F5.1–R1-F5.8 | Selected nested body, root reference/selected reference, inline-row parity, nested enclosing writer/recovery, masked root body, guard, and handoff regressions pass. `BodyDocument` carries the owner and folded call inputs. |
| R1-F5.9 | Plain prep/proxy, root/prompt/nested entry calls, supplied-key controls, guarded/tolerated calls, chained calls, recovery, and cycle regressions pass. The new shapes in the findings below were absent from that repair inventory. |
| R1-F5.10–R1-F5.12 | Invariant: an incomplete graph cannot prove a refusal. Inspected the added barrier on `reread_preflight_graph` with `RootPlanRequest::layers`; inline/referenced-list parity regressions pass. |
| R1-F5.13–R1-F5.14 | Referenced-root runtime distinguishes root row ownership from a nested document lifecycle; the topic page now states that distinction. Preserved the earlier decision that a direct single-document dry-run does not recursively preview prep targets. |

## Unblocked Findings

### R2-F1 — Sequence proof refuses completion checks that initialization or an earlier stop bypasses

**Priority: high. Authority: spec**, “Refuse there only if a prompt will run” and “Respect `skip`, `proxy`, and any other control action that can bypass this document's completion.” The spec also requires following action order and carrying unresolved control flow as uncertainty. The inputs below are ordinary supported lifecycle declarations.

**Defect class:** a future call or completion check is marked guaranteed without accounting for an earlier control action that can prevent reaching it.

In the Claudine library, [entry_handoffs](claudine/lib/src/composition/sequence/preflight/completion.rs) enumerates top-level calls independently of preceding conditionals. Its accompanying recovery test ignores `stop`, correctly for recovery but incorrectly as evidence that a later action in the **same event** will execute. A conditional stop can end that event first. Separately, [Walk::prompt and Walk::handoff_target](claudine/lib/src/composition/sequence/preflight/completion.rs) analyze pre-initialization text using `InvocationKnowledge::Run`, whose shared analysis intentionally assumes initialization has already settled. They omit the prompt's own initialization bypass.

Save this sequence beside `plain.md` containing `Plain.` and `needs.md` declaring `$schema: {summary: 'string(required)'}` with a nonempty body:

```yaml
kind: sequence
agent: goose
sequence:
  - name: plain
    prompt: ./plain.md
start:
  - when: "true"
    then: [stop]
  - prep: ./needs.md
```

`claudine sequence ./seq.yaml` refuses with `output/required-property`, naming `summary`, before any provider launch. The prep cannot execute: `stop` ends `start`, after which the plain task should run successfully. Wrapping only that prep in `when: "true"` makes the barrier leave it to runtime; the stop works and exactly one plain provider run succeeds. This isolates the erroneous reachability decision without changing which actions actually execute.

Another minimal case is a sequence prompt declaring the missing property with `initialize: [skip]`. The barrier refuses it instead of allowing its initializer to skip. Adding `when: "true"` to the task yields success with zero launches. Replacing skip with `initialize: [{proxy: ./plain.md}]` likewise succeeds with one launch when allowed to reach its turn, but the unguarded barrier refuses the abandoned source's completion requirement.

The sweep checked the public checked-sequence result for each placement below, plus representative real CLI sessions and dry-run JSON. “Certain refusal” means `completion_refusal()` returns the `summary` error. Controls include the unedited positive fixtures.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Root `start` call inventory | Conditional true stop, then prep | Certain refusal; CLI zero launches | No refusal for the unreachable prep; plain task launches once |
| R2-F1.2 | Nested sequence `start` call inventory | Same preceding stop | Certain refusal | Leave the unreachable call out of decisive proof |
| R2-F1.3 | Nested sequence `initialize` call inventory | Same preceding stop | Certain refusal | Stop ends this event before its prep |
| R2-F1.4 | Explicit prompt `start` call inventory | Same preceding stop | Certain refusal; CLI zero launches | Caller prompt launches; prep never runs |
| R2-F1.5 | Explicit prompt `initialize` call inventory | Same preceding stop | Certain refusal | No decisive finding for the later prep |
| R2-F1.6 | Chained target entry inventory | Root preps a caller whose start stops before another prep | Certain refusal | Preserve event reachability at each chain link |
| R2-F1.7 | Explicit prompt occurrence | Own initializer skips or proxies to a plain prompt | Certain refusal | No completion check of the skipped/abandoned source |
| R2-F1.8 | Root prep target occurrence | Target's own initializer skips or proxies | Certain refusal | Let target initialization select its actual route |
| R2-F1.9 | Root proxy target occurrence | Target's own initializer skips | Certain refusal | Target skips without a completion refusal |
| R2-F1.10 | Nested sequence prep target | Target's initializer skips | Certain refusal | No refusal over a check the target bypasses |
| R2-F1.11 | Prompt-task prep target | Target's initializer skips | Certain refusal | Same initialization semantics |
| R2-F1.12 | Chained prep target | Final target's initializer skips | Certain refusal | Same semantics at deeper links |
| R2-F1.13 | Dry-run handoff projection | Root stopped prep; target initializer skip | Exit 2, `missing/certain` error | No error asserting that either unreachable completion must fail |
| R2-F1.14 | Runtime controls | Guard only the call/task to defer proof; keep the same stop, skip, or proxy | Success: stopped prep one launch; explicit skip zero; prep-target skip one outer launch; proxy-target skip zero; initializer proxy one | Clean: confirms the successful runtime routes the barrier removes |
| R2-F1.15 | Existing shared/direct analysis | Start conditional stop; direct initialization skip | Shared stop walk terminates the event; retained direct skip test succeeds | Clean: retain these behaviors |
| R2-F1.16 | Other container/body placements | Root initialization; enclosing container controls; masked body hooks; groups | Root initialization precedes the barrier, enclosing controls avert certainty, body hooks do not execute, and group handoff targets are left to their turn by the existing conservative contract | Clean by these stage invariants; do not invent a body initializer |

**Recommended repair:** make call discovery aware of whether control can still reach each action in its event, including a stop inside a preceding conditional. An unknown branch may conservatively make a later call nondecisive; no expression evaluation is required. Before treating a prompt's completion as guaranteed, account for its still-pending initialization controls. Keep stop local to its event and skip/proxy local to the document route. Reuse the existing bounded lifecycle walk or its control summary; an exhaustive execution simulator is unnecessary. Add shared public-result regressions and a small number of fake-provider wiring controls for these rows.

### R2-F2 — Sequence prompt checks judge stale values from before initialization writes

**Priority: high. Authority: spec**, “Run the decisive live check after the initial `initialize` settles” and “Honor a route's actual read order. A write only counts if the check can observe it.” The spec requires using a prompt target's effective lifecycle on independent prep/proxy routes. This is a new sibling of R1-F2's omitted-before-read writer class, involving the document's own initialization rather than an earlier shell task.

**Defect class:** a state captured before initialization is used as the completion-admission state even though initialization writes the document before the required read.

In the Claudine library's [completion occurrence walk](claudine/lib/src/composition/sequence/preflight/completion.rs), ordinary prompt occurrences and handoff target occurrences set pending keys from earlier/enclosing writers but omit the target's own initialization file rewrites. They then analyze those old values as a settled run. In the CLI, [explicit prompt task preparation](claudine/cli/src/commands/wrap/sequence/task_run.rs) calls [compose_step_selecting](claudine/cli/src/commands/wrap/sequence/jit.rs) before the task document initializes, without deferring its verdict to the existing stabilized reread. The later admission consequently sees the stale composition too.

Use this `needs.md`, with the root sequence's `start` calling `prep: ./needs.md` and a plain task afterward:

```yaml
---
$schema:
  summary: string(required)
initialize:
  - set_frontmatter: ["./needs.md", "summary", "ready"]
---
Summary: {{ summary || '(pending)' }}
```

The barrier refuses with `output/required-property` before initialization runs. Put the root prep inside `when: "true"` and the same target initializes, rereads `summary: ready`, launches, and completes successfully; the plain outer task also launches. The equivalent proxy control succeeds with one target launch. No caller input supplies `summary` in either control.

The explicit sequence-prompt route is worse: adding `when: "true"` to that task passes the barrier, and its initializer really writes `summary: ready` to disk, but admission still refuses with `output/required-property`. The recorded events are the target's `blocked` followed by the root's `failure`, with zero launches. Its displayed agent prompt still says `Summary: (pending)`. Direct `compose` of the same document succeeds, launches once, and delivers `Summary: ready`. This separates the barrier defect from the later stale-state defect; repairing only the barrier will not repair explicit tasks.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Explicit prompt occurrence in the sequence proof | Own initialize sets the missing property on disk | Certain `summary` refusal | Carry the still-pending rewrite; recheck the initialized document |
| R2-F2.2 | Root prep target occurrence | Same target initializer | Certain refusal; CLI zero launches | No certain refusal before the target's read |
| R2-F2.3 | Root proxy target occurrence | Same initializer | Certain refusal | Same target read-order treatment |
| R2-F2.4 | Nested sequence entry prep target | Same initializer | Certain refusal | Same treatment at nested scope |
| R2-F2.5 | Prompt-task entry prep target | Same initializer | Certain refusal | Same treatment at prompt scope |
| R2-F2.6 | Chained target occurrence | Same initializer at the final prep target | Certain refusal | Preserve pending initialization through the chain |
| R2-F2.7 | Actual explicit-task preparation and admission | Task guard true; initializer writes `summary: ready` | File updated, stale fallback composed, target blocked, root failure, zero launches | Stabilized reread sees ready; launch and pass completion |
| R2-F2.8 | Dry-run ordinary prompt and handoff projections | Explicit task and root prep target with that initializer | Both exit 2 with `summary/missing/certain` | Account for the known initialization rewrite; do not publish a certain missing-value error |
| R2-F2.9 | Runtime direct/prep/proxy controls | Identical target; guarded call only to defer the barrier | Direct compose succeeds with prompt `Summary: ready`; prep succeeds with two total launches; proxy succeeds with one | Clean; reuse these working initialization/read semantics |
| R2-F2.10 | Plain-data initialization control | `initialize: [{set: {summary: ready}}]`, no loop | Existing test and public checked result still refuse | Clean: this event-local set does not persist through the reread; do not treat it as a file rewrite |
| R2-F2.11 | Root/container/body controls | Root initialization write and enclosing entry writes; body hooks masked | Retained root/body and enclosing-writer tests pass | Clean: preserve root initialization before barrier and the body's actual masking |
| R2-F2.12 | Passive report surfaces and core analysis | DMLS/`md` passive view; shared run analysis | Passive view models pending initialization; the run API explicitly requires already-settled values | Clean contract boundary: the Claudine callers must supply the right stage, rather than making `Run` replay initialization |

The bounded sweep covered both production constructors of these future prompt facts (`Walk::prompt`, `Walk::handoff_target`), their recursive placements, both dry-run projections (`completion_rows`, `handoff_rows`), and the later consumer that actually admits the explicit task. Group legs, task-file indirection, and nested explicit tasks use the same ordinary-prompt constructor; they do not have an independent validator to fix. Initialization mutations are already inventoried by `created_files` and `initializer_writes::writes_to_document`; no new mutation syntax or shell inspection is needed.

**Recommended repair:** reuse that initialization-write inventory when assembling future occurrence facts, retaining uncertainty for rewritten keys/unknown targets. Route an explicit task document that declares initialization through the existing bootstrap and stabilized reread before composing its final body, judging launch inputs, and checking completion admission. Preserve caller layers and do not initialize twice. Keep plain event-local `set` behavior unchanged. Verify both pre-first-task proof and actual task admission; the latter must assert the file write, delivered prompt, launch count, and completion result.

## Blocked Findings

None. Both findings have a recommended repair within the spec and existing lifecycle contract. No public format, safety default, or scope decision requires a human ruling.

## Recurrence

R2-F2 repeats the read-order defect class of **review-1.md, R1-F2 — Sequence proof ignores shell writers that run before a prompt is read**. It is a sibling the earlier sweep missed: the original sweep covered earlier tasks, enclosing hooks, body composition, and their serial/parallel propagation, but omitted the prompt's own initialization write before its stabilized read. The repair also added `Walk::handoff_target`, which has the same omission. The sweep now includes ordinary prompt facts, handoff facts at every enumerated caller placement, both reporting consumers, and actual explicit-task admission. None of the repaired shell-writer instances regressed.

R2-F1's top-level handoff enumeration is a new control-flow defect in machinery added by the R1-F5 repair. The explicit prompt's own initialization bypass is an additional occurrence of that reachability class. It is distinct from R1-F5's original unconditional omission of nested bodies and root references, which remains repaired. The recommended repair is bounded control-flow accounting, not an expansion of the requirement or a new general execution model.

## Verification and coverage

Reviewed the spec, plan, implementation log, the entire previous review and repair ledger, current production paths, retained tests, relevant docs, and caller/repo skill descriptions. Used the Claudine, Rust testing, Just, and Sniff skills. No agents were delegated, no provider network call was made, and no terminal or browser window gained focus.

The following requirements have L1 evidence, which is the appropriate level for their data and execution contracts:

| User-facing requirement | Verification boundary and result |
| --- | --- |
| Collect only required eager inputs in both modes; validate supplied values | Public preparation plus both eager-only PTY collection tests pass. PTY input collection introduces no new terminal keyboard-encoder contract. |
| Keep defaults, generated exemptions, nested constraints, lower-layer requirements, and raw JSON Schema | Shared launch-layer/placeholder and preparation tests pass. |
| Preserve winning document placeholders and caller null type errors | Public composition, supplier-origin tests, schema classifiers, and fake-provider sequence cases pass. |
| Body renders before start; completion reads later state | Fake-provider live prompt/fallback tests pass in both modes, including accepted inline edits and invalid-result routing. |
| Early refusal respects possible producers, skips, handoffs, and read order | Original controls pass; the new initialization and reachability failures are R2-F1/R2-F2. |
| Sequence-wide refusal, later values, guards, body masking, and inline/reference parity | Retained public graph and fake-provider cases pass; the new defects have public-result and CLI reproductions. |
| Inline exact-token warnings and completion enforcement | Shared analysis, real CLI, and published DMLS cases pass. |
| Dry-run grading, deferred-report deduplication, and authored locations | Original JSON/stderr tests pass; new false-certain rows are included in the findings. |
| Default Claudine run view, `--composed`, and unchanged ordinary-document behavior | Real `md` CLI tests pass, including output contract checks. |
| DMLS host selection, locations, registered code completion, and detail validation | Unpresented LSP-session tests pass. |
| Shipped prompt migration and PR commit/abort/unattended behavior | Read the migrated declarations and report-file creation ordering; all three frozen PR fixture tests pass. Internal prompt folders remain outside the normal suite. |

No spec requirement here depends on a physical-key event or terminal-emulator rendering behavior requiring L2/L3. The reviewed test modules are declared by their consolidated L1 targets; fixture tests are selected through the canonical `test-fixtures` feature. `just check-tier-coverage claudine darkmatter` reports zero stranded tests.

Retained-regression runs on Linux:

- Claudine: `just test-slice 'test(/^required_property/) | test(/required_property_tests::/) | test(/^prompt_launch_contract/)'` — **108 passed**, none at or above 5 seconds.
- Darkmatter: `just test-slice 'test(/^prompt_completion/) | test(/^prompt_launch/) | test(/required_property/) | test(/^lifecycle_created_files/)'` — **153 passed**, none at or above 5 seconds. This includes `md` and DMLS projections.
- Claudine: placeholder-origin, child-input-agreement, frozen PR, admission, and eager-only PTY slice — **37 passed**, one slow test named below.
- Darkmatter: supplied-value-origin, inherited-frontmatter, frontmatter-merge-order, and data-origin slice — **47 passed**, none at or above 5 seconds.

Temporary probes were appended to already-declared modules and selected through `just test-slice`. Five initial expected-success assertions failed with the false refusals recorded above. The bounded public-result observation sweep then confirmed 21 cases, including its clean controls. A seven-case live control sweep passed six cases and exposed the explicit-task stale-state failure; a separate observation verified that the file really contained `summary: ready` while admission still refused. Four dry-run observations, the direct rewrite control, and that stale-state observation passed their assertions about the current behavior. Finally, the initializer-proxy public-result/control probes passed. Observation-test success establishes the reported behavior, not correctness of that behavior.

All temporary test edits were restored byte-for-byte. The review's retained changes are this report, the previous review's `next` link, and implementation-record corrections. Existing implementation edits were preserved. Full area suites and cross-OS runs in the repair ledger are historical evidence, not runs repeated by this review. Cross-OS evidence is left to CI and does not affect readiness here.

### Input robustness matrix applicability

This work changes schema phase projection, semantic analysis, caller state, and diagnostic projections over existing parsed documents. It adds no configuration loader, deserializer, or file-format grammar; the configuration-reader robustness matrix does not apply. The YAML examples above exercise lifecycle semantics, not a new YAML loader. Inspected changed paths for `serde(default)`, optional presence conflation, `filter_map` string filtering, defaulted parse failures, and discarded parse errors. Passive lifecycle parse fallbacks retain their separate grammar diagnostics. The defects found concern stage/reachability facts, not new permissive configuration parsing.

### Reported slow tests

No new slow-test finding is raised. The one threshold crossing in this review is already part of the repair's reported sequence/dry-run contention group. Existing investigations and test splits are retained; this review made no third optimization attempt or full-package rerun.

| Test / group | OS | Earlier measurements | Latest measurement / record | Attempts and limits |
| --- | --- | --- | --- | --- |
| `sequence_child_inputs_agreement::a_later_valid_write_reaches_the_document_over_the_authored_value` | Linux | Repair reports this group at 5.0–5.7 s in the package; individual earlier/alone pair not recorded | This review's 37-test slice: **5.057 s** | Shared sequence dry-run cost investigated twice in the implementation record. No new speed claim; package and alone after-times were not measured here. |
| `required_property_dry_run::required_property_dry_run_task_initialize_set_matches_the_live_refusal` | Linux / Windows / WSL2 | Linux alone 4.2–4.4 s; package 5.1 s; Windows slice 7.5 s/package 13.8 s; WSL2 6.2 s | This review's Linux slice **4.842 s** | Existing shared-cause attempts; no full-package remeasurement. |
| `required_property_runtime::required_property_refusal_is_placed_at_its_declaration` and split successors | Linux | Pre-split package 5.45 s | Repair reports successors 0.9–1.2 s alone; current focused refusal tests below 5 s | Repair split cases while retaining assertions. |
| `required_property_dry_run::required_property_dry_run_union_and_reference_shapes_locate_the_declaration` and entry-prep combined predecessor | Windows | Package 6.8 s and 8.8 s respectively | Split cases reported, entry-prep successors 4.0–4.4 s in slice | Recorded split attempt; no Windows measurement in this review. |
| `required_property_runtime::required_property_of_an_arm_start_moves_away_from_launches_and_passes_completion` predecessor | Windows | 5.26 s | Split cases 2.5 s and 2.7 s | Recorded split attempt. |
| `required_property_dry_run::required_property_dry_run_earlier_shell_task_is_no_certain_error` | Windows / Linux | Windows package 7.9 s; slice 4.2 s | This review Linux slice **2.234 s** | Recorded single dry-run case; not split or reclassified. |
| Other earlier sequence/dry-run tests | Linux | Prior review lists `standalone_task_group_conflict_precedes_competing_group` 8.3 s alone/10.2 s package; `a_child_of_a_task_file_sequence_reads_its_entry_events::success` 7.2 s alone/9.7 s package; additional group samples | Repair's full Claudine run reports **604** slow under host load; not individually remeasured here | The implementation's two shared investigations found default-plan compilation cost; exact per-test final pairs are not recorded. |
| Earlier Darkmatter/DMLS and cross-OS slow groups | Linux / Windows / WSL2 / macOS | Prior review and implementation record contain named session-startup samples and per-OS counts | Repair reports **5** slow in its Linux Darkmatter run; Windows/WSL2 have additional contention-sensitive cases | Historical reports only. Missing individual figures are record limitations, not new findings. |

## Implementation record corrections

Corrected stale statements in [implementation-log.md](./implementation-log.md) in place: inherited-key ownership, mutable union discriminants, live declaration locations, and the old shell/nested-body/root-reference exclusions. Added a dated **2026-12-14** note explaining the corrected behavior and its verification. Also narrowed the blanket safe-barrier claim to record the initialization/control-flow exceptions reproduced in this review. Historical passing counts remain unchanged. These corrections are not findings or human-review items. The spec and its frontmatter were not edited.

## Repair

> **started at:** 2026-12-14T07:50:32-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Sequence proof refuses completion checks that initialization or an earlier stop bypasses. **Class:** a future call or completion check is treated as guaranteed without accounting for an earlier control (a `stop` in its own event, possibly under `when:`, or the target's own `initialize` skip/proxy) that can prevent reaching it. **Scan:** `grep -rn "InvocationKnowledge::Run" claudine darkmatter` (7 hits, 3 code sites: `completion.rs`, `admission.rs`, `document_check/inputs.rs`); `grep -rn "entry_handoffs\|decisive\|completion_refusal\|root_handoffs\|has_entry_handoff" claudine` (50 hits, ~15 non-test); `grep -rn "completion_rows\|handoff_rows" claudine` (6 hits) | fixed | All 26 child rows fixed or clean (18 fixed incl. late R2-F1.26; 8 clean). Reachability is one bounded walk (`RouteReach`, `entry_handoffs`, `initialize_route`) shared by the barrier, handoff enumeration, and both dry-run projections; `InvocationKnowledge::Run` unchanged |
| R2-F1.1 | Root `start` call inventory: conditional stop then prep → no refusal; plain task launches once | fixed | `completion.rs` `entry_handoffs` now walks each stack in order with `RouteReach` (Never/Maybe/Always; static `when` via Darkmatter `static_guard`, now `pub`); unreachable calls dropped, Maybe calls never decisive. Lib `required_property_root_start_prep_after_a_stop_is_unreachable`; CLI `required_property_sequence_root_prep_after_a_stop_never_refuses` (success, 1 launch `Plain.`) |
| R2-F1.2 | Nested sequence `start` call inventory, same preceding stop → not decisive | fixed | `required_property_container_entry_prep_after_a_stop_is_unreachable` (start case) |
| R2-F1.3 | Nested sequence `initialize` call inventory, same preceding stop → stop ends the event before the prep | fixed | `required_property_container_entry_prep_after_a_stop_is_unreachable` (initialize case) |
| R2-F1.4 | Explicit prompt `start` call inventory, same stop → caller launches; prep never runs | fixed | `required_property_prompt_entry_prep_after_a_stop_is_unreachable` (start case) |
| R2-F1.5 | Explicit prompt `initialize` call inventory, same stop → no decisive finding | fixed | `required_property_prompt_entry_prep_after_a_stop_is_unreachable` (initialize case) |
| R2-F1.6 | Chained target entry inventory: caller's start stops before another prep → reachability preserved per link | fixed | `required_property_chained_prep_after_a_stop_is_unreachable`: only the link is judged |
| R2-F1.7 | Explicit prompt occurrence whose own initializer skips or proxies → no completion refusal of the bypassed source | fixed | `Walk::prompt` takes `here.route.min(initialize_route(..))`; Never → no findings, Maybe → possible warnings. Lib `required_property_prompt_whose_initialize_leaves_is_not_refused` (skip, proxy), `…_may_leave_is_possible`; CLI `required_property_sequence_prompt_whose_initialize_skips_runs` (0 launches, success), `…_proxies_runs` (1 launch `Target.`) |
| R2-F1.8 | Root prep target whose own initializer skips or proxies → no refusal | fixed | `Walk::handoff_target` applies the target's `initialize_route`; `required_property_handoff_target_whose_initialize_leaves_is_not_refused` (root prep, skip and proxy) |
| R2-F1.9 | Root proxy target whose initializer skips → no refusal | fixed | same test, root proxy case |
| R2-F1.10 | Nested sequence prep target whose initializer skips → no refusal | fixed | same test, nested sequence prep case |
| R2-F1.11 | Prompt-task prep target whose initializer skips → no refusal | fixed | same test, prompt-task prep case |
| R2-F1.12 | Chained prep target whose initializer skips → no refusal | fixed | same test, chain-tail case |
| R2-F1.13 | Dry-run handoff projection (root stopped prep; target initializer skip) → no certain error | fixed | `required_property_dry_run_root_prep_after_a_stop_is_no_error`, `required_property_dry_run_prep_target_whose_initialize_skips_is_no_error` |
| R2-F1.14 | Runtime controls: guarded call/task with the same stop/skip/proxy → success routes unchanged (clean control) | clean | Runtime routes untouched; new CLI tests run the unguarded stop/skip/proxy routes to success; `required_property_sequence_guard_skipped_prompt_never_launches` still passes |
| R2-F1.15 | Existing shared/direct analysis: start conditional stop; direct initialize skip → retained (clean control) | clean | Darkmatter change limited to exposing `static_guard`; Darkmatter 153-test slice green |
| R2-F1.16 | Other container/body placements (root initialize, enclosing controls, masked body hooks, groups) → clean by stage invariants | clean | Existing root-initialize, enclosing-control, masked-body, and group tests pass unchanged in the 126-test slice |
| R2-F1.17 | Found by sweep: group-leg prompt (`Walk::task` Group branch → `Walk::prompt`) whose own initialize skips/proxies → leg not decisive | fixed | `required_property_group_leg_whose_initialize_leaves_is_not_decisive` (skip → no findings; maybe-skip → warning) |
| R2-F1.18 | Found by sweep: `Walk::prompt` `decisive`/`averted` ignore the document's own `initialize` controls (core of F1.7/F1.8) | fixed | `Walk::prompt`/`Walk::handoff_target` combine the reach route with the document's `initialize_route`; `OccurrenceFacts` carries the route |
| R2-F1.19 | Found by sweep: `document_check/inputs.rs` `handoff_rows` publishes every enumerated handoff finding regardless of reachability (incl. start prep after the caller's own initialize skip) → unreachable handoffs never produce an error row | fixed | `handoff_rows` receives only reachable handoffs; `required_property_prompt_start_prep_after_its_own_initialize_skip_is_unreachable` |
| R2-F1.20 | Found by sweep: `document_check/inputs.rs` `completion_rows` (`CompletionRead::Checked`) for a sequence prompt task whose own initialize skips/proxies → no certain error row | fixed | `required_property_dry_run_task_whose_initialize_skips_is_no_error` |
| R2-F1.21 | Found by sweep (unconfirmed): `previewed_completion` (`CompletionRead::Direct`) — direct `compose --dry-run` of a document whose initialize skips/proxies → no certain error; reproduce first | fixed | Reproduced first (dry run reported `summary missing/certain` error). `inputs.rs` `previewed_completion`: certain bypass → no findings, possible → downgraded. `required_property_dry_run_compose_whose_initialize_leaves_is_no_error` |
| R2-F1.22 | Found by sweep (unconfirmed): sequence dry-run rows when the root `initialize` skips/proxies → no certain error for tasks/handoffs; reproduce first | fixed | Reproduced (lib and CLI tests failed without the root route). `attach_completion` reads the root's `initialize` route. Lib `required_property_root_initialize_that_leaves_refuses_nothing`; CLI `required_property_dry_run_root_initialize_skip_is_no_error`. See R2-F1.26 for the live-barrier correction |
| R2-F1.23 | Found by sweep: `PreflightGraph::has_entry_handoff` gate → clean if over-approximation only enables the walk | clean | `has_entry_handoff` only decides whether the walk runs (over-approximation is safe); it now also ignores unreachable calls |
| R2-F1.24 | Found by sweep: `controls`/`nodes_control`/`container_reach`/task `setup:` averting → clean if `stop` ends only that event | clean | `controls`/`nodes_control`/`container_reach`/setup unchanged; `stop` there ends only that event, so children still run; container controls still avert certainty (existing tests pass) |
| R2-F1.25 | Found by sweep: live per-attempt admission (`admission.rs` `PromptAdmission`, `loop_control.rs` `admit_prompt_phase`) → clean if it runs after `run_initialize_stages` | clean | `admit_prompt_phase` runs after `run_initialize_stages` and the stabilized read; CLI skip test (0 launches, success) exercises it |
| R2-F1.26 | Found late: the root `initialize` route from R2-F1.22 is applied to the live barrier too, where root `initialize` has already fallen through; a root conditional skip that did not fire must not weaken a live certain refusal | fixed | New `SequenceCheckRequest::root_initialize_ran` (live barrier and failed-run report `true`, dry run `false`); the root `initialize` route applies only while that event is still pending. Lib `required_property_live_root_initialize_guard_that_fell_through_still_refuses` (certain + decisive live; possible in the dry-run projection) |
| R2-F2 | Sequence prompt checks judge stale values from before initialization writes. **Class:** a state captured before a document's own `initialize` runs is used as its completion-admission or launch-input state although `initialize` rewrites that document before the stabilized read. **Scan:** `grep -rn "root_initialize_writes\|root_initialize_unknown"` (10 hits); `grep -rn "compose_step_selecting"` (5); `grep -rn "declare_writes\|writes_to_document"` (9); `grep -rn "fn completion_rows\|fn handoff_rows"` (2); `authors_initialize\|bootstrap_document(\|reread_and_audit(` (17) | fixed | All 22 child rows fixed or clean (13 fixed incl. late R2-F2.20–.22; 9 clean). Own `initialize` file rewrites reuse `created_files` → `writes_to_document` in the barrier and dry run; live explicit tasks defer every schema verdict to the post-`initialize` reread; launch controls keep their pre-`initialize` load |
| R2-F2.1 | Explicit prompt occurrence in the sequence proof whose own initialize sets the property on disk → rewrite pending; no certain refusal | fixed | `completion.rs` `own_initialize_rewrites` (reuses `created_files` → `writes_to_document`) adds the occurrence's own `initialize` file rewrites to `pending`; `unknown_keys` makes it non-decisive. Lib explicit-task test plus `required_property_prompt_whose_initialize_rewrites_unknown_keys_is_possible`; stubbing the helper out failed 3 new lib tests |
| R2-F2.2 | Root prep target occurrence, same initializer → no certain refusal; CLI launches | fixed | `Walk::handoff_target` uses the same helper; lib root-prep-target case |
| R2-F2.3 | Root proxy target occurrence, same initializer → no certain refusal | fixed | lib root-proxy-target case |
| R2-F2.4 | Nested sequence entry prep target, same initializer → no certain refusal | fixed | lib nested-sequence `start` prep target case |
| R2-F2.5 | Prompt-task entry prep target, same initializer → no certain refusal | fixed | lib prompt-task `start` prep target case |
| R2-F2.6 | Chained target occurrence, same initializer at the final prep target → no certain refusal | fixed | lib chain-tail case |
| R2-F2.7 | Actual explicit-task preparation/admission (`task_run.rs` `run` → `jit::compose_step_selecting`): guard true; initializer writes `summary: ready` → stabilized reread, prompt shows `Summary: ready`, one launch, completion passes | fixed | `task_run.rs` `runs_own_initialize` makes `validate()` and `run()` defer the schema verdict; `jit.rs` `compose_step_selecting` skips pre-validation and prepares with `SchemaStage::DeferToStabilizedReread` (and `prepare_document_selecting` instead of `post_shell_validate`, which ignored the deferral), so the post-`initialize` reread is judged, composed, and admitted; `initialize` still runs once in the existing pipeline. CLI fake-provider test in `required_property_sequence.rs` sees the file write, delivered `Summary: ready note=given` (caller `with:` preserved), one launch, events `needs initialize`, `root success` |
| R2-F2.8 | Dry-run ordinary prompt and handoff projections (`completion_rows`, `handoff_rows`) → no certain missing error | fixed | Through the lib change: `required_property_dry_run_initialize_rewrite_of_its_own_file_is_no_error`; reverting the lib fix fails it and the live sequence test |
| R2-F2.9 | Runtime direct/prep/proxy controls → succeed (clean control) | clean | Direct/prep/proxy routes untouched (prep/proxy targets go through `prepare_and_run_active_document` staged boot); regression slices `sequence_task_providers`, `lifecycle_handoff_state`, `handoff_owners`, `lifecycle_prep` (198 passed) |
| R2-F2.10 | Plain-data `initialize: [{set: {summary: ready}}]` → still refuses (clean control; must stay) | clean | Plain `set` and writes to another file still refuse: lib `required_property_initialize_set_or_other_file_rewrite_still_refuses`; CLI `required_property_sequence_prompt_whose_initialize_sets_is_refused_at_its_turn` (0 launches, `output/required-property`); `required_property_dry_run_task_initialize_set_matches_the_live_refusal` passes |
| R2-F2.11 | Root/container/body controls → retained (clean control) | clean | Retained root/body/enclosing-writer tests pass in the 137-test slice |
| R2-F2.12 | Passive report surfaces and shared `Run` analysis → contract boundary retained (clean) | clean | `InvocationKnowledge::Run` unchanged; callers supply the stage (own rewrites as pending, `root_initialize_ran`) |
| R2-F2.13 | Found by sweep: `root_body`/`nested_body`/`body` occurrences → clean if masked events and container initialize already in `Reach` | clean | Body occurrences analyze with a default (masked) lifecycle, so no own `initialize` exists; container `initialize` is already in `Reach` |
| R2-F2.14 | Found by sweep: nested container entry input discovery (`preflight/mod.rs` `declare_writes`) → clean if it already declares the container's own initialize rewrites | clean | `preflight/mod.rs` nested container entry already calls `declare_writes` for the container's own `initialize`; `sequence_containers` slice passes |
| R2-F2.15 | Found by sweep: dry-run input/launch rows for an explicit task (`document_check/tasks.rs` `written_before_called` → `launch.rs` `runtime_late_reason`) omit the prompt's own initialize rewrite → an eager key the initializer writes is not reported missing | fixed | `document_check/initialized.rs` `own_rewrites` feeds `tasks.rs` `written_before_called`; `required_property_dry_run_eager_value_its_own_initialize_writes_is_no_error`. Live eager counterpart (Found late) `required_property_sequence_eager_value_its_own_initialize_writes_runs`. Orchestrator found the unknown-key half missing (rows judged `parameters/missing` error): `preview.rs` `rewrites_unknown_keys` now also honors the prompt's own unknown-key rewrite; `required_property_dry_run_eager_value_its_own_initialize_may_write_is_no_error` fails without it (`parameters/missing` error) and passes with it |
| R2-F2.16 | Found by sweep (unconfirmed): `document_check/selection.rs` `launch_schema_refusal` `LaunchStage::Task` arm lacks the `authors_initialize` skip that `Direct` has → reproduce; no refusal of a key initialize writes | clean | Reproduced: the dry-run `Task` arm refuses a wrong-typed selection hint the task's `initialize` would rewrite, but the live run refuses it too, before `initialize`, in a sequence task and in direct `compose` (hints are read first). Dry run matches live, so no defect. Pinned by `required_property_dry_run_hint_its_own_initialize_rewrites_is_refused_like_the_run` (dry exit 2 with one `parameters/invalid-type`; live same code, no launch) |
| R2-F2.17 | Found by sweep: `task_run.rs` `validate` reads before initialize (shell/late-value checks) → its stored `document_epoch`/`prepared_context` must survive the F2.7 staged route | clean | The task still runs through the existing `jit` path; the context `validate()` stores is still consumed; regression slices `sequence_containers`, `loop_cli`, `sequence_child_inputs_agreement`, `compose_initialize_acceptance`, `lifecycle_call_form_invocation`, `tts_prewarm` (140 passed); `sequence_groups`, `dry_run_initialized_files`, `document_check_initialize_guard` (178 passed); `initialize_state_matrix` (134 passed) |
| R2-F2.18 | Found by sweep: `iterate.rs` `compose_with_late_collection` (body steps) → clean if masked body after container initialize | clean | `iterate.rs` body-step path not changed; composes the masked body after container `initialize`; regression slices pass |
| R2-F2.19 | Found by sweep: `phase1c.rs` root step validation probe → clean if after root initialize with its writes layered | clean | `phase1c.rs` probe runs after root `initialize` with its writes layered; not on the changed path |
| R2-F2.20 | Found late: a live **eager** required property that the task's own `initialize` writes was refused before `initialize` ran (`jit` pre-validation and `post_shell_validate` ignoring the deferral), and the pre-run barrier in `validate()` judged it too | fixed | Same `runs_own_initialize` deferral; `required_property_sequence_eager_value_its_own_initialize_writes_runs` |
| R2-F2.21 | Found late: the dry run's own-rewrite keys (R2-F2.15) also marked the task's launch controls (`timeout`, `interactive`) as known only at launch, although a task's launch keeps the controls it loaded before its own `initialize`; the full suite caught it as `dry_run_launch_values::task_timeout::its_own_initialize_deleting_the_timeout_keeps_the_conflict` (dry exit 0 instead of 2 `session/conflict`) | fixed | New `PromptTask::own_rewritten` (`document_check/mod.rs`), read by inputs (`inputs.rs` deferral, completion pending and possible-row), and preview (`preview_session`), not by `launch.rs`; `check_authored_controls` uses only the turn session's unknown-key rewrites. Slice `dry_run_launch_values::task_timeout`, `required_property_dry_run`, `required_property_sequence`: 62 passed (live half still refuses with no launch) |
| R2-F2.22 | Found late: `sequence_initialize_include_preflight::existing_include::a_sequence_whose_include_exists_runs_unchanged` pinned the earlier boundary that a sequence step's prompt is composed before its own `initialize`, so content that event appends to an existing include was absent from the delivered prompt | fixed | **Decision:** the R2-F2.7 repair (required by the review and the spec flow "initialize and stabilized read → … → Compose prompt") makes a step compose from its post-`initialize` reread, as `compose` and `proxy`/`prep` targets already do. The alternative, deferring only the schema verdict while still delivering the pre-`initialize` body, would leave `Summary: (pending)` in R2-F2.7's delivered prompt, which the review rejects. The static preflight rule (an include must exist before the sequence starts) is unchanged and its L2 test is untouched. The test now asserts the appended marker is delivered; module doc updated; slice `sequence_initialize_include_preflight`, `sequence_jit`, `sequence_inline_source_format`: 25 passed. Raised as a human-review item |

> **inventory complete:** 46 rows

### Outcome

**Complete.** Elapsed: about 3 h 26 min (07:50 to 11:16, 2026-12-14).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Every child and late row is fixed or clean, with no open rows.

One decision is raised for human review (see `human-review-items`): R2-F2.22. A sequence `prompt:` step now composes from the reread after its own `initialize`. This reverses an earlier recorded boundary that delivered the pre-`initialize` body.

Final verification:

| Command | Host | Result |
| --- | --- | --- |
| `just test` (claudine) | Linux | 18158 passed, 0 failed; 484 slow under host load. None of this repair's new tests were slow. The only slow tests on changed paths were the existing `dry_run_launch_values::task_timeout::its_own_initialize_deleting_the_timeout_keeps_the_conflict` (5.15 s) and `…::interpolated_timeout` (5.73 s). Both were under 5 s in focused slices (4.4 s earlier), so no attempt was made. |
| `just test` (darkmatter) | Linux | 21398 passed, 0 failed; 6 slow (existing) |
| `just lint` (claudine, darkmatter) | Linux | exit 0 |
| `just check-tier-coverage claudine darkmatter` | Linux | 0 stranded |
| `just test-slice 'test(/^required_property/) \| test(/required_property_tests::/) \| test(/^prompt_launch_contract/)'` | Linux | 137 passed (review baseline 108) |
| `just cross-check claudine\|claudine-cli\|darkmatter --os windows` | build-win | pass: 8282 / 8019 / 15121 passed |
| `just cross-check claudine\|claudine-cli\|darkmatter --os wsl` | build-wsl | pass: 8381 / pass / 15204 passed |
| `just cross-check claudine\|claudine-cli\|darkmatter --os macos` | bolt | pass: 8381 / 9455 / 15205 passed |

Why a cross-OS check applied: the change modifies the Darkmatter library (`static_guard` made public), so its blast radius covers more than three packages.

The cross-check logs keep only each package's last 40 lines, so per-OS slow counts were not captured in full. The visible WSL2 tail shows existing `claudine-cli` dry-run tests at 30–38 s while all three rigs ran at once, and none of them belong to this repair. The Claudine slow-test backlog is the existing shared-cause group listed above in "Reported slow tests". No third attempt was made.
