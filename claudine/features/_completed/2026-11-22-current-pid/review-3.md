---
$schema: feature-review.yaml
ready: false
findings:
  - id: R3-F1
    priority: high
    description: Sequence task guards get no PID assistance in the editor
    result: fixed
  - id: R3-F2
    priority: high
    description: The editor misses unknown current members that composition rejects
    result: fixed
  - id: R3-F3
    priority: low
    description: The unknown-member error still describes current as a copy of ctx
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-30T17:31:34+00:00"
spec: 2026-11-22-current-pid/spec.md
implemented: true
description: "A **feature** review of `2026-11-22-current-pid/spec.md`"
feature: 2026-11-22-current-pid/review-3.md
previous: 2026-11-22-current-pid/review-2.md
next: "2026-11-22-current-pid/review-4.md"
implemented-by: claude/opus
repaired-on: "2026-11-30T17:42:07+00:00"
---

# Review 3 — Process IDs in `current`

**Production readiness is false.** Both review 2 repairs hold at their recorded sites. Three findings remain. The editor overlooks PID expressions in sequence task guards and fails to flag invalid `current` paths across otherwise recognized expression sites. The runtime's unknown-member message also gives an outdated description of the namespace. All three repairs can proceed under the existing decisions.

## Previous Finding Verification

The required instances are from the [review 2 repair ledger](./review-2.md#finding-ledger). Review 1’s seven findings were closed in [review 2](./review-2.md#previous-finding-verification). No earlier finding remained open, and neither earlier review contains an author ruling.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F1 — The editor loses PID information inside frontmatter expressions | R2-F1.1–.3: quoted and block titles, custom metadata, inline prompt and sections. R2-F1.4–.5: lifecycle guards and actions. R2-F1.6–.7 and .10: loop predicates and gate guards. R2-F1.8–.9: body, sequence action, unselected host and unmarked text. R2-F1.11–.13: folded collection callback, folded type-definition argument and the untyped semantic-token control. | **verified fixed** | The three `current_member_sites` protocol tests passed, including exact completion edit ranges, one suggestion per name, declared types and authored key targets. I repeated the original cursor requests using the shipped language server and a freshly published Claudine bundle. Both names answered at every original positive site and stayed absent in the visibility and plain-text controls. Direct checks on `loop.while` and added multiline values also passed. The folded callback and folded type-definition tests passed. The latter withholds edits. The semantic-token provider only reads marked spans and schema-typed expression values in frontmatter, so a guard without either classification has the same token behavior across layouts. | A different expression site, the task guard beside a sequence executable, still gets no answers. See the newly found sibling R3-F1. |
| R2-F2 — A built-in member collision hides a second current extension | R2-F2.1–.3: single extension, built-ins and duplicate-only controls. R2-F2.4–.6: mixed collisions in either order, in both files and with disjoint members. R2-F2.7: standalone and generated-record controls. R2-F2.8–.10: rejected trigger labels, incomplete function catalogs and locally refused namespaces. R2-F2.11: unused type declarations outside the duplicate check. | **verified fixed** | A freshly published bundle loaded cleanly. With `time` added in either or both files, named conflicts still produced both root locations and both repeated `agent_pid` locations. Renaming the second member to `project_pid` left only the root and built-in conflicts. In-process tests passed for those cases, reserved names, generated records, the standalone envelope, rejected trigger labels, incomplete function catalogs and locally refused namespaces. The loader holds the admitted identities through the duplicate pass and refuses the entire host on any error. Root admission and unused-type checking are separate from the cross-file name decision. | None. |

The focused runs also reproduced the relevant review 1 controls. The migration guard and selected-catalog selector tests passed, as did authored-key navigation, the launch-boundary cases, the strict text-only argument checks and the documentation contract. Both native Windows publication tests and eight macOS boundary tests remain covered by the qualifying measurements recorded in review 2. This iteration reran the named work on Linux.

## Unblocked Findings

### R3-F1 — Sequence task guards get no PID assistance in the editor (high)

**Authority (spec).** Acceptance criterion 5 says “Claudine launch checking and DMLS agree on both members and their types” and requires completion and hover. The resolver and tooling section requires the same catalog for expression binding, member and argument checking, and editor answers. A task author can use `when: "current.claudine_pid > 0 && current.agent_pid == null"` beside a prompt executable. Claudine evaluates it and runs the task, while DMLS treats it as ordinary text and offers no help with either member.

**Defect class.** The editor's frontmatter classification misses an executable expression because the sequence schema advertises it as a generic string.

**Invariant.** For the same PID expression in an identified document, moving a guard between a task and a lifecycle event or changing its YAML layout preserves catalog-based editor answers. Changing the true guard's null comparison from `==` to `!=` skips the task. Moving the text to an unrelated data key gives it no expression answers.

I published Claudine's bundle in a temporary home and opened the Markdown in the shipped DMLS binary. I sent all three cursor requests for both PID names. The accepted runtime controls use the same named prompt and a fake Goose child that writes a marker. “All three” below means one PID completion, typed hover and navigation to the installed PID declaration.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Root sequence task guard | The same named prompt step using a quoted `when` in a block mapping or a flow mapping | Both ran and wrote the marker. The editor gave none of the three answers for either member. | All three answers in both layouts. |
| R3-F1.2 | Root sequence task guard's YAML projection | The same `when` wrapped in a literal block and in a folded block | Both ran and wrote the marker. Neither member got an editor answer in either layout. | All three answers in both layouts. |
| R3-F1.3 | Inline sequence and its descendants | Guard beside the inline `sequence:` executable, then beside the prompt inside it | Both ran and wrote the marker. No editor answers for either member. | All three answers on both task rows. |
| R3-F1.4 | Group task and group leg | Guard beside the `group:` executable, then beside the prompt under `group.tasks` | Both ran and wrote the marker. No editor answers for either member. | All three answers on both task rows. |
| R3-F1.5 | Argument checking of task and lifecycle guards | Replace the two reads with `keys(current.claudine_pid)` and `first(current.agent_pid || 1)` as call arguments | DMLS flagged both incompatible arguments in the lifecycle guard and neither in the task guard. In the task, Claudine rejected `keys` when the guard ran, before the child wrote a marker. | Both argument errors appear while editing either guard. |
| R3-F1.6 | Root lifecycle guard and loop controls | Quoted, literal, folded and continued plain `start[].when`, root `loop.while`, `loop.until` and `loop.gate[].when` | All three answers. The continued plain and folded lifecycle examples also ran the guarded action. | Keep these answers. |
| R3-F1.7 | Nested container lifecycle and loop controls | Inline sequence and group `start[].when`, and a folded `loop.until` in each container | All three answers. The runtime ran the named child in all four cases. | Keep the same answers from the selected catalog. |
| R3-F1.8 | Other expression and plain-text routes | Body, title, custom metadata, prompt, sections, lifecycle action, typed values, folded collection callback and type-definition argument, plus an unrelated `when` data field and a misplaced `group.when` | Body and frontmatter PID controls passed their available cursor requests. The callback and type-argument tests passed, including no edit offered for its inexact range. The plain data field had no PID answers, and Claudine rejected the misplaced group guard. A false task guard skipped the child. | Preserve recognized expressions, leave data alone, and keep task placement and runtime selection rules. |

The shared `task-fields.when` declaration serves root steps, nested steps and group legs. Make it identify an expression for the editor so it uses the established expression provider at every depth. Keep Claudine's guard placement and error contract. Prefer a schema change if it preserves that contract, and verify it with a single installed-bundle editor fixture covering the shared task shape and a nested leg. [Claudine task declaration](claudine/registration/sequence.yaml#L57), [Claudine task guard evaluation](claudine/lib/src/composition/sequence/task/mod.rs#L368), [Darkmatter frontmatter expression selection](darkmatter/dmls/src/providers/frontmatter/cursor_expression.rs#L69)

### R3-F2 — The editor misses unknown current members that composition rejects (high)

**Authority (spec).** The resolver and tooling section says to use “the same catalog for expression binding, member and argument checking, DMLS completion and hover, and runtime membership” and to “keep unknown members unknown.” The [implementation plan](./plan.md#phase-2--align-evaluation-and-tooling) calls for DMLS member diagnostics in the body, frontmatter, collections and lifecycle. In Claudine, mistyping `current.claudine_pid` as `current.claudine_pidd` fails composition. DMLS publishes no corresponding diagnostic, even on sites where its argument checker correctly knew the original member was a number.

**Defect class.** The editor's diagnostic pass checks the reserved name at the start of a path but does not validate the member the path selects.

**Invariant.** A valid dotted read, including a parenthesized read of the same expression, passes member checking. Adding one character to either PID key or replacing it with the retired nesting `current.ctx.cwd` produces a located member diagnostic under Claudine. The same valid PID under a host that declares no such member remains unknown. Bare `current` and its placeholder behavior stay valid.

I used the same installed bundle as above. I opened each valid expression, edited just the member, and read the language server's published diagnostics. As a wiring control, I also used `keys(current.claudine_pid)` to verify each site invokes the argument checker where applicable. A matching `claudine compose --dry-run --json` body succeeded for the declared name and exited 2 for both misspellings and `current.ctx.cwd`. The editor produced the following results.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F2.1 | Body interpolation | Known wrapper PID, either misspelled PID, retired nested path and incompatible argument | Valid read was clean. All three invalid paths were silent. The argument error was reported. | Flag the invalid paths and preserve the correct argument finding. |
| R3-F2.2 | Frontmatter strings | The same reads in a quoted `title` interpolation | Same result as the body. | Report the invalid paths at the reads. |
| R3-F2.3 | Expression-typed values | The same reads in a condition declared as `expression` in `$schema` | Same result as the body. | Report the invalid paths at the reads. |
| R3-F2.4 | Lifecycle guards and action interpolations | The same replacements in `start[].when` and `start[].info` | Both ran the editor's argument check. Neither reported any of the invalid member paths. | Report the invalid paths in both readers. |
| R3-F2.5 | Loop predicates | The same replacements in `loop.until` | The argument error appeared, and all invalid member paths were silent. | Report the invalid paths as in a lifecycle predicate. |
| R3-F2.6 | Collection callback | The same replacements in the predicate of a typed `::filter` | The argument error appeared, and all invalid member paths were silent. | Report the invalid paths in the callback's own expression scope. |
| R3-F2.7 | Sequence task guard | Same replacements beside a named prompt step | The editor published no member or argument finding. Claudine rejected the misspelled wrapper PID before running the prompt. | Once R3-F1 classifies the guard, use the same member check here. |
| R3-F2.8 | Selection and placeholder controls | Registered host with the extension, a host without it, default Darkmatter, and dotted versus placeholder selectors | The existing tests distinguish host selection for completion, hover, runtime admission and call checking, and distinguish the two selector forms. There is no separate editor check of the dotted member under any of those catalogs. | Reuse the selected catalog for the member finding and keep the selection and placeholder decisions. |

Put the member check where parsed expressions already receive call checks and resolve the path through the selected catalog. Reuse the runtime's dotted-path contract and the repository's error registry and editor guardrails. Limit the repair to paths that the shared resolver can prove unknown. The editor already uses whole-scalar ranges when a precise authored range is unavailable. One fixture can exercise the shared check across the existing diagnostic entry points. [Darkmatter editor's expression diagnosis](darkmatter/dmls/src/providers/dsl.rs#L873), [frontmatter expression diagnosis](darkmatter/dmls/src/diagnostics/frontmatter.rs#L1192), [collection diagnosis](darkmatter/dmls/src/providers/collections.rs#L50), [Darkmatter runtime membership](darkmatter/lib/src/markdown/compose/context/current.rs#L475)

### R3-F3 — The unknown-member error still describes current as a copy of ctx (low)

**Authority (spec).** The author's namespace decision states that under an extending host, “`current` becomes a superset of `ctx`.” Claudine's error for `current.claudine_pidd` correctly identifies an unknown member but says “`current` mirrors the `ctx` variables by name.” The same wording appears in the direct dry-run and task-guard errors. For an author debugging a PID typo, it suggests that the two legitimate PID names also belong under `ctx`, or that neither belongs under `current`.

Update the shared Darkmatter error wording to acknowledge host additions while preserving the hint about direct paths. The reserved-root descriptor's docs and editor description, Claudine's context binding table and the repo skill's binding-time summary have the same drift. Scope their one-to-one description to shared keys. Preserve the existing error code and successful lookups. [Darkmatter error](darkmatter/lib/src/markdown/compose/expression/error.rs#L463), [reserved-root description](darkmatter/lib/src/markdown/compose/expression/catalog/roots.rs#L89), [Claudine context table](claudine/docs/topics/state-management/context-variables.md#binding-time-eager-ctx-lazy-current), [Claudine repo skill](.claude/skills/claudine/cli-commands.md#L67)

## Blocked Findings

None.

## Recurrence

- **R3-F1** is a newly found sibling of **R2-F1 — The editor loses PID information inside frontmatter expressions**, itself a sibling of review 1's **R1-F3 — PID declaration locations are inaccurate or missing**. The repair handles the layouts and fields named in the ledger. Its sweep covered sequence lifecycle and loop expressions but omitted conditions attached directly to executable task rows. The shared task declaration explains the omission across root, nested and group rows.
- **R3-F3** is a newly found sibling of review 1's **R1-F7 — The guides misstate PID availability and the shape of current**. The earlier changes corrected the documentation checked by the existing guard. The runtime's unknown-path message and the shared root descriptor still describe the former key set.

## Input Robustness

Invalid registration input produces a located refusal when a source position exists and publishes no profile. The verification below lists valid shape exceptions and the tested boundaries.

| Validator or loader | Control and exceptions | Verification |
| --- | --- | --- |
| Namespace envelope | Omitted `extend` and explicit `false` select ordinary mode. The explicit Boolean `true` enables extension mode. An explicit `$schema: {}` is an empty declaration. | Simplified Schema Level 1 tests covered explicit null spellings, quoted Boolean, number, string and collection shapes, absent or invalid payloads, malformed property declarations and valid member imports. Installed tests covered explicit null and wrong types on the envelope and located refusals of reserved or conflicting declarations. |
| YAML loader | A commented flow mapping is a valid namespace document with the same keys as the block form. | Standalone and installed tests passed for duplicate keys, trailing invalid content and a second YAML document. Installed block, flow and quoted keys retained their positions. |
| Generated catalog record | Explicit null represents no extension. A non-null entry declares a single named object. | Public record tests checked the required field, wrong root, invalid definitions, built-in collision and a round trip. |
| Installed manifest and lifecycle artifact | A valid publication agrees with the compiled catalog, including after republish. | The Claudine CLI round trip passed. A matching outer digest with the wrong inner catalog hash was refused. The fresh-bundle probes and public library tests confirmed that mixed name collisions publish no host. |

## Verification by Acceptance Criterion

| Criterion | Strongest evidence |
| --- | --- |
| 1. Real IDs and existing outputs | Level 1 uses subprocess IDs recorded independently by the fake provider and harness, including a spoofed launch environment. Existing injection and event metadata keep the captured PID. |
| 2. Spawn and cleanup availability | Level 1 CLI checks passed for dry run, preflight block, refused spawn, normal and failed exit, setup failure after spawn and cancellation before and after spawn. |
| 3. Launch paths and fallbacks | Level 1 covered streaming, captured, wire and retained launches and both fallback outcomes. Two Level 2 tmux cases also exercised inherited output through retry and matched each process ID to its event. |
| 4. Attempt and container isolation | Level 1 covered retry, resume, loop passes, proxy, prep, successive steps and overlapping group legs. Tests compare the event reads with each launch and check empty provider-free container scopes. |
| 5. Typing, selection and passive behavior | Level 1 library, CLI and DMLS tests passed for the numeric, nullable, strict text-only, enumeration and host-isolation cases. Direct Level 1 editor and CLI probes uncovered the two editor gaps in R3-F1 and R3-F2. |
| 6. Registration integrity and collisions | Level 1 covered the published and compiled catalogs, re-publication, integrity mismatch, collision sites and standalone validation. |
| 7. Shell approval boundary | Level 1 direct and sequence calls refused both PIDs as command bytes. Typed controls executed and guard-only reads worked. |
| 8. Portable observations and discovery | Level 1 provider-count and broken-repository controls passed. Captured and inherited launch tests use the same spawn observation. Cross-OS qualification remains with CI. |

Linux Level 1 verification ran 68 focused Darkmatter tests, 74 Claudine area tests, 12 additional Claudine spawn and cancellation tests, five Claudine library typing and approval tests, and 19 Simplified Schema envelope tests plus the 2,255-test minimal suite. All passed within the five-second limit. The focused tmux run recorded two executions with no skip. The area recipe subsequently returned 1 when it required the same tmux evidence from `claudine-gen`, where the filter selects no test. The Claudine CLI's two inherited-output assertions and their backend proof passed.

A separate focused Darkmatter run reproduced the failure already recorded in review 2 for the unrelated draft `darkmatter/features/2026-11-30-log-entries/event.md`. Its `classification` schema has a trailing comma before the constraint separator. The registered-current CLI check in that run passed. This review used scoped Linux verification and the prior repair's recorded remote timings.

The implementation record now describes heading selection for `::file`. A direct compose reproduced exclusion of a heading and its content, and a dated note records the correction. [Implementation log](./implementation-log.md#record-corrections-on-2026-11-30)

## Repair

> **started at:** 2026-11-30T17:42:07+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Sequence task guards get no PID assistance in the editor | fixed | Defect class: an executable expression slot is declared by its schema as a generic string, so the editor's expression classification skips it. `task-fields.when` in `claudine/registration/sequence.yaml` is now `expression` (the type lifecycle `when` and `loop.while`/`until` use), shared by root steps, nested steps and legs; `shipped.json` regenerated. Sweep: lifecycle/initialize conditionals, action/bundle `when`, loop predicates and Darkmatter's `md-lifecycle.yaml` were already `expression`; group objects declare no `when`; hook-action `when` and event matchers in `claudine-config.yaml` are evaluated in the hook scope (not document scope) and matchers accept regexes, so they stay strings; loop `action(s)` strings are the loop mini-language. Decision: schema over a DMLS special case (reviewer's preference; also gives `md schema validate` and launch the same typing); `not-empty` dropped because `expression` refuses it, and blank guards still fail as unparsable. Dry run reported a blank/unparsable guard twice (schema `format` row plus parser row); `document_check/tasks.rs` now reconciles a schema `format` problem with `TaskWhenInvalid` on a string guard (`dry_run_root_independent::mixed_owner::{when_empty, when_unparsable}`). New `darkmatter/dmls/tests/l1/claudine_task_guards.rs` against the installed registration fails with the old declaration and passes now. Docs: `sequences.md` task guards. |
| R3-F1.1 | Root task guard, quoted `when` in block and flow mappings: completion, hover, navigation for both PIDs | fixed | `claudine_task_guards` cases `root-block`, `root-flow`: one completion, typed hover, navigation to installed `current.yaml` key, both members. |
| R3-F1.2 | Root task guard as literal and folded blocks: all three answers | fixed | Cases `root-literal` (`|`) and `root-folded` (`>-`): same three answers. |
| R3-F1.3 | Inline sequence task and its nested prompt task guards: all three answers | fixed | Case `inline-sequence`: guard beside `sequence:` and beside the inner prompt. Runtime: new `sequence_grammar_matrix::inner_when_{true_runs,false_skips}_the_inner_step`. |
| R3-F1.4 | Group task and group leg guards: all three answers | fixed | Case `group`: guard beside `group:` and beside the leg prompt; runtime cells `leg_when_{true,false}_*` pass. |
| R3-F1.5 | Argument checks (`keys(current.claudine_pid)`, `first(current.agent_pid \|\| 1)`) reported in task guards as in lifecycle guards | fixed | `task_guards_check_pid_arguments_and_group_when_stays_unknown`: `dm.expression.incompatible_call` on root-step `keys(current.claudine_pid)`, leg `first(current.agent_pid || 1)` and both lifecycle guards. |
| R3-F1.6 | Root lifecycle guards and loop controls keep their answers | clean | Case `root-lifecycle`: `start[].when`, `loop.while`, folded `loop.until`, `loop.gate[].when` all answer (controls pass with old and new declaration). |
| R3-F1.7 | Nested container lifecycle and loop controls keep their answers | clean | Case `nested-lifecycle`: `start[].when` and folded `loop.until` inside an inline sequence and a group answer. |
| R3-F1.8 | Other expression routes keep answers; unrelated `when` data field gets none; misplaced `group.when` still refused | clean | A `when` under `with:` and in an undeclared `schedule:` mapping get no answers; misplaced `group.when` is a `dm.schema.*` unknown key in DMLS and still refused by Claudine (`group_when_is_rejected`); `step_when_that_raises_fails_the_step` keeps `TaskWhenEvaluationFailed`; `sequence_grammar_matrix` keeps every invalid-guard message across formats; `claudine_schemas::task_when_and_container_loop_schema_shapes` adds unparsable cases at three depths. Existing `current_member_sites` tests pass (94 DMLS tests). |
| R3-F2 | The editor misses unknown current members that composition rejects | fixed | Defect class: the editor's diagnostic pass checks the reserved root name at the start of a path but never validates the selected member against the selected catalog. One membership rule: `current.rs::current_member_kind`, used by `CurrentScope::resolve_current` and by the new public `unknown_current_member(path, catalog)`; one library check `expression/current_member_check.rs::unknown_current_member_diagnostics`, using `site.declared().global_catalog()` (the catalog completion, hover and call checks already use); one DMLS entry `call_check::current_member_diagnostics`, wired into `call_diagnostics` (body, `when=`, collections, frontmatter `{{ }}` and typed values), `member_diagnostics` (`$( … )` pieces), `stack_call_diagnostics` and both guarded lifecycle branches (`FrontmatterCalls::check_current`). New registered code `dm.expression.unknown_current_member`, ranged on the member name, else the whole read. Only provable failures: bare `current`, steps below a known member, `current['x']` and `(current).x` (runtime `null` placeholders) are never flagged. Lib test `the_static_membership_check_agrees_with_the_lazy_root` compares static and runtime answers for 13 paths under three catalogs. Disabling the check fails every new test; disabling only `check_current` fails exactly the two lifecycle tests. Sibling roots: `ctx` (runtime warns and returns `null` for any key; callers may supply keys, so nothing is provably unknown), `err` and `timing` (missing members read `null`) are not runtime rejections and are not flagged. Full `darkmatter-lsp` package: 2221 passed. Docs: `dmls/docs/diagnostics.md`, `docs/lsp/features.md`, `dmls-schema-support.md`, `darkmatter-expressions.md`, `use-dmls/features.md`, repo skill `dmls.md` and `expressions.md`. |
| R3-F2.1 | Body interpolation: misspelled PIDs and `current.ctx.cwd` flagged, argument finding kept | fixed | `darkmatter/dmls/tests/l1/current_member_diagnostics.rs`::body_interpolation: PIDs and `(current.claudine_pid)` clean; `claudine_pidd`, `agent_pidx`, `current.ctx.cwd` one error each on the member; `keys(current.claudine_pid)` keeps `incompatible_call` only. |
| R3-F2.2 | Frontmatter `title` interpolation flags invalid paths | fixed | `frontmatter_title`, same six reads and results. |
| R3-F2.3 | `expression`-typed `$schema` values flag invalid paths | fixed | `schema_expression_value`, same results. |
| R3-F2.4 | Lifecycle `start[].when` and `start[].info` flag invalid paths | fixed | `lifecycle_guard` and `lifecycle_action_interpolation`, same results. |
| R3-F2.5 | Loop predicates (`loop.until`) flag invalid paths | fixed | `loop_predicate`, same results. |
| R3-F2.6 | `::filter` callback predicate flags invalid paths | fixed | `filter_callback` (typed `::filter` predicate in the callback scope), same results. |
| R3-F2.7 | Sequence task guard uses the same member check once classified | fixed | `sequence_task_guard` (guard classified by the R3-F1 repair), same results. Runtime counterpart: `claudine/cli/tests/l1/task_guards.rs::a_misspelled_current_member_in_a_guard_has_its_own_code`. |
| R3-F2.8 | Selected catalog drives the member finding; host without extension, default Darkmatter; bare `current` and placeholder selectors stay valid | fixed | `default_darkmatter_has_no_pid_member_and_placeholders_stay_clean` and `a_host_without_the_extension_leaves_the_pid_unknown`: `current.claudine_pid` flagged under default Darkmatter and a host without the extension, clean under Claudine; `keys(current)`, `current.branch`, `current.branch.name` and both placeholder forms clean everywhere. |
| R3-F3 | The unknown-member error still describes current as a copy of ctx | fixed | Defect class: descriptions of the reserved `current` root still state a one-to-one copy of `ctx` after host extension made it a superset. Sweep (`rg` for the mirror phrasing outside features/fixes) fixed also: `darkmatter/schemas/darkmatter.yaml` `current` description (`just shipped-schemas` regenerated both `shipped.json`; `global_catalog.rs` pinned line updated), caller skill source `use-claudine/composition.md`, `dmls/docs/diagnostics.md`, `darkmatter-expressions.md`, `docs/cli/data-contracts.md`, repo skill `darkmatter/expressions.md`; `use-darkmatter/authoring.md`, `partials/context-variables.yaml` and `lazy_roots.rs:445` describe only shared keys and stay. Decision (departs from the review's "preserve the existing error code"): the runtime previously reported this error under the catch-all `dm.expression.evaluation_failure` (Claudine: `composition.expression_invalid`, `composition.failed` for a task guard, `composition.lifecycle_invalid`), which the repository's "Errors are for document authors" principle forbids, so composition now reports `dm.expression.unknown_current_member` and Claudine maps all three sites to the registered `composition.unknown_current_member` with `detail.path` (Claudine's catalog only holds Claudine-category codes, as with `unknown_function`). Alternative kept-code was rejected because an author could not tell the failure apart with `err.code`. Successful lookups are unchanged; control cases keep other failures' codes. |
| R3-F3.1 | Darkmatter unknown-member error wording acknowledges host additions, keeps direct-path hint and code | fixed | `ReservedRootPathUnknown` now reads "`current` holds the `ctx` variables by name, plus any members the selected host adds, so there is no `current.ctx.*` or `current.env.*` nesting" (direct-path hint kept). Tests: `lazy_roots::extended_current::an_unknown_member_fails_under_its_own_code_on_every_surface`, `compose_report_diagnostics.rs` (two cases), `claudine error::tests::an_unknown_current_member_has_its_own_code_at_every_site`, `current_boundaries::an_unknown_current_path_is_an_error`, `task_guards::a_misspelled_current_member_in_a_guard_has_its_own_code` (real run; root `failure` handler matches `err.code`). |
| R3-F3.2 | Reserved-root descriptor docs and editor description | fixed | `catalog/roots.rs` module doc, `mirrors` field doc, `current` description (DMLS hover) and test doc scoped to shared keys plus host members. |
| R3-F3.3 | Claudine context-variables binding table | fixed | `context-variables.md`: PID rows with no `ctx` counterpart, "for a shared key the spelling is a direct mirror", plus a `failure` handler example on `err.code`; the documentation-contract test passes. |
| R3-F3.4 | Repo skill `cli-commands.md` binding-time summary | fixed | `.claude/skills/claudine/cli-commands.md` limits the equivalence to shared keys and names both PID members. |

### Outcome

**Complete.** Elapsed about 1 h 10 min (17:42–18:52 UTC).

Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 20 instance rows are closed: 17 fixed, 3 clean, none open.

Orchestrator reconciliation: the R3-F3 code change broke five `diagnostic_source_provenance` cases that use `current.nosuch` as a stand-in evaluation failure. Their expected code is now `dm.expression.unknown_current_member`; the `1 / 0` controls keep `dm.expression.evaluation_failure`. `md compose --output json` reports the new code for a plain `::block`, a nested `::block`, and `::file … when=`.

Final verification (Linux):

- `just lint` in `darkmatter/` and `claudine/`: exit 0.
- `just test` in `darkmatter/`: 18,862 passed, none at or above 5 s. The run used `-- --skip darkmatter_features`. That test fails only on the unrelated, concurrently edited draft `darkmatter/features/2026-11-30-log-entries/event.md` (`classification` schema: `expected enum member, found Semicolon`), the same failure reviews 2 and 3 recorded. The unfiltered run stopped on that test alone.
- `just test` in `claudine/`: 15,870 passed, none at or above 5 s.
- `just check-tier-coverage darkmatter` and `just check-tier-coverage claudine`: 0 stranded.
- `just publish-skills` in `claudine/` and `darkmatter/`: `use-claudine`, `use-darkmatter`, `use-dmls` published.
- Cross-OS check not run: the changes are schema types, expression membership, error codes, and docs, with no path, process, or OS-specific code.
