---
$schema: feature-review.yaml
ready: false
findings:
  - id: R3-F1
    priority: high
    description: Enforced root-union matches still reject imported defaults in CLI composition
    result: fixed
  - id: R4-F1
    priority: high
    description: A receiver-side neighbor makes an invalid eager default succeed
    result: fixed
  - id: R4-F2
    priority: medium
    description: An unselected file arm changes validation of a plain-string default
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-15T19:45:52-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-4.md
previous: 2026-12-05-repo-relative-file-values/review-3.md
implemented-by: claude/opus
repaired-on: "2026-12-15T20:09:16-08:00"
next: 2026-12-05-repo-relative-file-values/review-5.md
---

# Review of repository-relative file values

The fix is **not production ready**. The setter repair now carries the original evaluation's file bindings, including function-selected and context-dependent copies. Most imported-default repairs also work. An enforced root-union file match still fails in the actual composition commands, however, and the default projection has two other defects: it accepts a missing declaring target when the receiver has a neighbor, and it changes the validation of a default selected as ordinary text.

All three findings can be repaired within the specification. No author decision is needed.

## Previous Finding Verification

Read all three earlier reviews and review-3's complete repair ledger, including its late additions. None contains a human ruling. Review-1's findings and review-2's R2-F1 were previously closed; no blocked earlier item remains.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F2 — Transclusion setters discard identity when a copy needs the full expression context | R2-F2.1–R2-F2.40: selectors, both setter forms, child readers, reference checks, approvals, nested constructors, collection scope, quoting, pending evaluation, documentation, and all three consumers | **verified fixed** | The 151-test file-value/lookup slice and 151-test setter/default/union slice passed. Inspected the single-evaluation transfer from the body interpolation result through `DataRanges` to composition, preflight, and graph parsing; the restricted reconstruction and `SetterLookup` are gone. Documentation now states the copy-versus-built-text rule. | None of its required instances remains open. |
| R3-F1 — Union selection judges imported file defaults from the receiving document | R3-F1.1–R3-F1.23: six container shapes, declaring/shadowed/rooted controls, early readers, referenced schemas, triggers, validation, editor diagnostics, Claudine decisions, matches, attribution, and documentation | **partially fixed** | All 36 existing shape/leaf/lookup combinations and the existing CLI/editor/Claudine controls passed. The claimed match test in .17 places the file inside a mapping, where that match is suggestion-only. An independent enforcing root-union reproduction succeeds through direct composition and schema validation but fails through both actual composition CLIs and sequence execution. | Keep .17 open for enforced matches, and .19 for Claudine's completed-value verdict in that case. The remaining sweep is below. R4-F1 and R4-F2 are separately identified siblings; the original container existence cases remain fixed. |

The ledger was checked as follows; these groups cover every child, including the sites recorded as clean.

| Required children | Verification |
| --- | --- |
| R2-F2.1–.16, .19, .30–.31 | Existing selector, constructor, chained, scoped, quote, direct-target, ordinary-text, precedence, isolation, and cache controls pass. |
| R2-F2.17, .21–.29, .32–.33 | Call-bearing indexes, conditions and fallbacks, captured context reads, nested leaves and collection items now reach the bound file in child reads, reference checking, and command discovery. |
| R2-F2.18 | Checked the topic, repo skill, and helper contracts: no function-call exception remains. |
| R2-F2.20 | The pending-input scan precedes file selection; the previous review did not establish a binding defect there. No grammar change is needed. |
| R2-F2.34–.36, .38 | All three readers take the prepared body's bindings. The obsolete lookup and inventory entry are removed; lookup inventory tests pass. |
| R2-F2.37, .40 | Pending shell-dependent setters, whole-object templates, bare list-valued members, and literal-template controls pass. |
| R2-F2.39 | Inspected other transfers and ran Claudine's file-value/provenance/parity controls: existing recorded bindings are copied rather than reconstructed by a second evaluation. |
| R3-F1.1–.10 | All six receiving shapes, both leaf forms, and all three lookup setups pass, including identity on the copied default and the absolute reader. |
| R3-F1.11–.16 | Existing referenced-schema, trigger, schema CLI, editor diagnostics, and prompt/container validation/status/control tests pass. |
| R3-F1.17 | Existing test passes but does not enforce its match. Actual enforced scalar/list/root-schema cases fail in full CLI composition; see the carried finding. |
| R3-F1.18 | Topic and skill changes accurately describe the intended declaring-file rule; they do not authorize either new sibling defect. |
| R3-F1.19–.20 | Existing Claudine post-compose/default-values/with controls pass. Enforced root-union defaults still fail on actual launch, so .19 is only partial. |
| R3-F1.21 | Existing no-target-anywhere attribution control passes. It misses the receiver-only neighbor, now R4-F1. |
| R3-F1.22–.23 | The typed-shell check filters to shell-result keys, which cannot contain inserted object defaults; public normalization inserts no defaults. Those stated invariants exclude the original inserted-default case. |

## Unblocked Findings

### R3-F1 — Enforced root-union matches still reject imported defaults in CLI composition

**Authority: spec.** “Schema selection, `match(...)`, completion, and diagnostics keep the original origin and use the selected path where needed.” Acceptance criterion 2 explicitly requires a root union's `match(...)` to judge the selected path. This remains part of R3-F1.17 and the completed-value consumer in R3-F1.19.

**Defect class:** a later composition verdict judges an already materialized schema default without consistently retaining the declaring context used by its successful initial selection.

Create `types/note.md` and these two documents:

```yaml
# types/types.yaml
kind: schema
types:
  Note: file(eager; match(./*.md); default(./note.md))
```

```markdown
---
$schema:
  - spec: Note@../types/types.yaml
  - spec: number(required)
---
SPEC={{ spec }}
```

Run from the checkout root:

```sh
md schema validate docs/prompt.md
md compose docs/prompt.md --frontmatter
```

Validation exits 0. Composition exits 1 with `parameters/invalid-type`, reporting that `"types/note.md" is not of type "number"`: the valid file arm was lost. Using a second file arm instead gives `parameters/invalid-value` about the match. Expected: exit 0 and `SPEC=types/note.md`.

This is confirmed through `CliProcessFixture`, not just a manually located executable. The corresponding Claudine compose and sequence fixtures also fail before the fake provider launches. Direct public `Markdown::compose_with` and `compose_preflight` controls accept the same default, so this is a disagreement between initial preparation and the actual command's later checks.

The repair's `file_value_imported_default_match_is_judged_from_its_declaring_file` test cannot establish the required result: its match is nested inside a mapping. Simplified Schema's [file-match selection contract](simplified-schema/lib/src/file_match.rs) enforces these globs for eligible top-level properties of a root union; the nested mapping's glob only suggests candidates.

Sweep: followed the default through [default materialization](darkmatter/lib/src/markdown/compose/document_files.rs), [schema verdicts](darkmatter/lib/src/markdown/compose/schema_validation.rs), the full [md command](darkmatter/cli/src/commands/compose.rs), and Claudine's [completed-value validation](claudine/lib/src/composition/schema/mod.rs). Keep the declaring context through all later checks, including checks of already filled values; an absolute operand alone does not supply the directory from which a relative glob is judged.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.17 | Actual `md compose` | Imported scalar default, enforcing root union | Exit 1; valid file arm rejected | Exit 0; declaring file |
| R3-F1.19 | Claudine compose completion/launch | Same root-union default | Exit 1; provider not launched | Launch with `spec=types/note.md` |
| R3-F1.24 | Actual `md compose` | Imported file-list default, `default(["./note.md"])`, enforcing root union | Exit 1, including wrong-type report for the list | Exit 0; bound declaring-file item |
| R3-F1.25 | Actual `md compose` | Root union declared in referenced `types/schema.yaml` | Exit 1 | Exit 0 |
| R3-F1.26 | Public composition | Imported scalar, original request | Clean: spelling and binding select `types/note.md` | Same |
| R3-F1.27 | Public shell preflight; reference CLI | Imported scalar; graph/reference preparation | Clean: preflight returns an empty approval set; reference validation succeeds | Same |
| R3-F1.28 | Schema-validation CLI | Imported scalar/list and referenced root schema | Clean: exit 0 | Same |
| R3-F1.29 | Inline root-union default | Default and note beside the receiving document | Clean: exit 0, `docs/note.md` | Same |
| R3-F1.30 | Single-schema control | Imported default outside an enforcing root union | Clean: exit 0, `types/note.md` | Same |
| R3-F1.31 | Enforced nonmatching control | Declaring note is Markdown; both file arms require text-file globs | Clean: validation/composition refuse | Refuse |
| R3-F1.32 | Claudine sequence execution | Same imported scalar as a prompt task | Exit 1; zero successful tasks | Successful task using declaring file |
| R3-F1.33 | Editor/early schema-only verdicts | Raw default candidate before materialized-value reuse | Clean by the shared validator contract: `validate_instance` selects from the declaring file before judging; existing editor/early controls and the independent raw-schema command pass | Keep that behavior |

Add an enforcing root-union regression through the actual CLI and completed-value path. Preserve the suggestion-only behavior of nested and single-schema matches.

### R4-F1 — A receiver-side neighbor makes an invalid eager default succeed

**Authority: spec.** A default resolves “from its source context,” and “Eager files still require an existing regular file.” Acceptance criteria 2 and 3 require the selected file and its consumers to keep that meaning. A file beside the receiver cannot satisfy an explicit relative reference written by the declaring schema.

**Defect class:** failed resolution discards a default's declaring origin, allowing a later validator to accept the same relative text from the receiving document.

Reuse the imported `Paths` fixture from review-3, with `spec: file(eager; default(./note.md)) | literal(none)`. Delete `types/note.md` and retain only `docs/note.md`. A directory at `types/note.md` gives the same failure.

Both composition and schema validation succeed. Composition keeps `spec: ./note.md`, leaves an early frontmatter copy null, and resolves `absolute(paths.spec)` and `::file {{ paths.spec }}` to the receiver's note. Claudine compose and sequence execution send that neighbor's contents to the fake provider.

In Darkmatter, [DocumentFiles::select_default_leaves](darkmatter/lib/src/markdown/compose/document_files.rs) skips the leaf when selection fails, without preserving a failed declaring-context judgment. [EffectiveSchema::select_default_files](darkmatter/lib/src/markdown/schemas/mod.rs) does the same; `declared_default_view` supplies no replacement when no leaf resolved. The remaining raw text is then judged from the receiver.

Sweep: both default-selection helpers and every downstream decision using their result, across plain/union leaves, all six receiving shapes, imported/referenced/trigger origins, missing and non-file targets, editor output, status, launch controls, graph preparation, shell approval, and actual launches.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | Mapping materialization | Imported plain/union default; receiver-only note | Accepted, copy null, no binding | Refuse missing declaring target |
| R4-F1.2 | List traversal | Same below item 0 | Accepted, no binding | Refuse |
| R4-F1.3 | Dictionary traversal | Same below `main` | Accepted, no binding | Refuse |
| R4-F1.4 | Root-pattern traversal | Same below a pattern member | Accepted, no binding | Refuse |
| R4-F1.5 | Object-union selection | Same inside the selected object alternative | Accepted, no binding | Refuse |
| R4-F1.6 | Root-union selection | Same inside selected root alternative | Accepted, no binding | Refuse |
| R4-F1.7 | Referenced-schema default | Plain/union leaf declared in `types/schema.yaml` | `md compose` / `md schema validate` accept receiver note | Refuse |
| R4-F1.8 | Trigger default | Plain/union leaf declared in `schemas/layer.yaml` | Schema/composition accept receiver note | Refuse |
| R4-F1.9 | Newly matched trigger | Document default first supplies the trigger's match value | Composition accepts receiver note | Refuse |
| R4-F1.10 | Eager kind check | Directory at declaring target; regular file at receiver | Accepted, reads receiver | Refuse non-file declaring target |
| R4-F1.11 | Presence/default application | Written null instead of absent leaf | Accepted and replaced with raw default | Apply default, then refuse its missing target |
| R4-F1.12 | Early and body readers | Frontmatter copy, `absolute()`, transclusion | Copy null; body addresses/includes neighbor | No successful composition |
| R4-F1.13 | Reference graph and validation | Neighbor has a broken link | Visits `docs/note.md` and reports that link | Refuse invalid schema default before following neighbor |
| R4-F1.14 | Shell preflight | Neighbor contains `::shell echo neighbor` | Approval set contains `echo neighbor` | Refuse default; no candidate from neighbor |
| R4-F1.15 | `md schema validate` | Plain/union; imported/referenced/trigger declaration | Exit 0 | Exit 1, attributed to default |
| R4-F1.16 | DMLS diagnostics | Plain/union default; receiver-only note | Empty diagnostics | Diagnostic identifying invalid default |
| R4-F1.17 | Claudine prompt/container pre-validation | Same plain/union fixtures | Both accept | Refuse invalid default |
| R4-F1.18 | Claudine status | Same two validation modes | `paths` is `Valid` | Invalid default |
| R4-F1.19 | Claudine launch-control verdict | Same two modes | One default retained, zero refusals | Default is not accepted as valid |
| R4-F1.20 | Claudine compose | Imported union default, fake provider | Exit 0; provider receives neighbor | Refuse before launch |
| R4-F1.21 | Claudine sequence | Same child as prompt task | Exit 0; provider receives neighbor | Refuse before task launch |
| R4-F1.22 | Valid controls | Declaring-only and both-neighbor setups; all six shapes, both leaf forms | Clean: declaring file selected | Same |
| R4-F1.23 | Missing-everywhere control | Neither note exists | Clean: refused and attributed to default | Same |
| R4-F1.24 | Repository-rooted control | Missing `&/types/note.md`, receiver note exists | Clean: refused | Same |

Retain the declaring context for failed as well as successful eager resolution. Report a missing/non-file default at its declaration; never fall back to a receiver-relative check. This needs no new syntax, error family, or permission rule.

### R4-F2 — An unselected file arm changes validation of a plain-string default

**Authority: spec.** “Apply the spelling after the effective schema selects a file” and “Ordinary strings ... keep their existing behavior.” The default below belongs to the string alternative selected by `kind: text`; the file alternative is ruled out.

**Defect class:** a schema search treats an eager-file marker in any alternative as authority to replace a string before checking the alternative that actually applies.

For example, import this type:

```yaml
kind: schema
types:
  Text:
    spec: string(max(12); default(./note.md))
```

```markdown
---
$schema:
  - kind: literal(file)
    paths:
      spec: file(eager)
  - kind: literal(text)
    paths: Text@../types/types.yaml
kind: text
paths: {}
---
body
```

When `types/note.md` exists, both `md compose` and `md schema validate` fail: the validator says its absolute path exceeds 12 characters. Removing that unrelated file makes both commands succeed with the nine-character string `./note.md`. The existence of a file must not change this text alternative's length check.

This unusual combination is medium priority. The repair is bounded: only a selected file leaf receives file semantics. It does not require a general protection layer for arbitrary strings.

In Darkmatter, [declares_eager_file_at](darkmatter/lib/src/markdown/schemas/rewrite.rs) deliberately searches every union alternative without judging it. The default selectors then replace the leaf in the whole validation instance. That replacement also reaches validators for the selected non-file alternative through [select_default_files](darkmatter/lib/src/markdown/schemas/mod.rs).

Sweep: all receiving union shapes and all on-disk default origins, then the validators, editor diagnostics, and Claudine classification/control decisions that consume the replacement.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F2.1 | Root-union verdict | Imported string default; discriminator selects text | Absolute-path length failure | Accept raw string |
| R4-F2.2 | Object-union verdict | Discriminator inside `paths` | Same failure | Accept |
| R4-F2.3 | List-item union | Selected text object below item 0 | Same failure | Accept |
| R4-F2.4 | Dictionary-value union | Selected text object below `main` | Same failure | Accept |
| R4-F2.5 | Root-pattern union | Selected text object below a pattern key | Same failure | Accept |
| R4-F2.6 | Referenced schema | Root union/default declared in schema file | Same failure | Accept |
| R4-F2.7 | Trigger schema | Valid object-union trigger payload, selected text object | Same failure | Accept |
| R4-F2.8 | Schema CLI | Same five receiving shapes and file-backed sources | Exit 1 | Exit 0 |
| R4-F2.9 | DMLS | Imported text default under root union | False `parameters/invalid-value` diagnostic about absolute length | No diagnostic |
| R4-F2.10 | Claudine status | Object union, prompt/container modes | `paths` is `Invalid` | Valid/defaulted input |
| R4-F2.11 | Claudine launch-control defaults | Same modes, requested `paths` | Zero defaults retained | Keep valid default |
| R4-F2.12 | Claudine pre-validation | Optional object input | Returns success, but status/control consumers above still misclassify it; this return alone does not prove the default valid | Accept without losing the valid default |
| R4-F2.13 | No selected file exists | Same five union shapes, declaring note removed | Clean: both commands accept raw string | Same whether file exists or not |
| R4-F2.14 | No alternate file declaration | Ordinary imported string default | Clean: both commands accept with note present | Same |
| R4-F2.15 | Authored-value control | Same string explicitly written in root-union document | Clean: both commands accept with note present | Same |
| R4-F2.16 | Inline-default control | Same root union/default written inline, rather than in an on-disk schema | Clean: both commands accept | Same |

Make the declaring-context file view specific to the file interpretation being judged. A marker in an unselected alternative must not rewrite what a string/literal alternative validates. Preserve the valid imported-file cases from the previous repair.

## Blocked Findings

None. No finding waits on an author decision.

## Recurrence

- **R3-F1 is an unchanged required case from review-3.md:** enforced matches and the completed-value consumer remain incomplete. The repair checked a suggestion-only nested match and a launch without an enforcing match, leaving the actual required branch decision unchecked.
- **R4-F1 is a sibling missed by review-3.md R3-F1's sweep**, in the default-origin class previously seen in review-2.md R2-F1 and review-1.md R1-F1. Its no-target control removed both files. The missing sibling keeps the receiver's file while removing, or changing the kind of, only the declaring target.
- **R4-F2 is a regression in the broader default-projection machinery added by the R3-F1 repair.** The sweep checked file-or-literal alternatives whose file default should win, but not a discriminator selecting a constrained non-file alternative at the same position.

Default preparation keeps acquiring new projections that later checks interpret differently. The requirement has a concrete boundary: preserve the supplier's context, and give file semantics only to the selected file interpretation. The ordinary missing-file/enforced-match cases are high priority; the unusual non-file-alternative combination is medium.

## Verification and requirement coverage

Used the Rust, Rust testing, Darkmatter, biscuit-file, Just, OS, and relevant Claudine/Simplified Schema guidance. Temporary probes extended declared L1 test modules and used the existing public fixtures and fake providers. All probe edits were removed and every touched Rust file was restored byte-for-byte to its pre-review contents. Only this review, the previous review's next link, and implementation-record corrections remain as review edits.

Focused existing suites on Linux:

| Scope | Result |
| --- | --- |
| File composition/transclusion/reads/effects, lookup inventory, imported-default CLI/editor controls | 151 passed |
| Setter/default-reader/recursive-caller/union/config-array controls | 151 passed |
| CLI file-value/output/report and launch-spelling controls | 134 passed |
| Claudine file-value/provenance/default/approval parity | 130 passed assertions; four previously reported slow tests below |
| Simplified Schema defaults and file matching | 111 passed |
| Tier coverage for Darkmatter, Claudine, Simplified Schema | Zero stranded tests |

Commands were the area's canonical `just test-slice` filters. Simplified Schema's recipe does not support `test-slice`; it refused before running tests, so its same `just _test simplified-schema --features work-counters,terminal` recipe ran with `BISCUIT_TEST_NARROW` instead. Full suites, lint, formatter, and remote-OS runs were not repeated. No test changed terminal or browser focus. The saved review also passed `md schema validate` against `feature-review.yaml`.

Diagnostic probes deliberately failed to print their collected public results. The final matched CLI probes exercised the shipped command builders; their failures are reproduction evidence, not failures among the existing suites above. CLI matrices also changed only the target's presence/kind or one schema/value field in copies of the existing imported-default fixture.

| Acceptance criterion | Appropriate verification level and evidence | Assessment |
| --- | --- | --- |
| 1: Git comparisons and caller spellings in both CLIs | L1 actual CLI fixtures and public composition | Existing controls pass |
| 2: Eager/default/with leaves, unions, matches, ordinary text and lazy values | L1 public results, schema/editor/CLI tests and default sweeps | R3-F1, R4-F1, R4-F2 remain |
| 3: Bound reads, transclusion/actions, plain strings, lazy miss and mutation boundary | L1 filesystem/public API and actual CLI fixtures | Bound controls pass; invalid-default neighbor is R4-F1 |
| 4: Parent/child transfers, sequences, reuse, isolation and replacement | L1 fake-provider CLI and public transfer/cache tests | R2-F2 fixed; invalid defaults still affect actual launches |
| 5: Worktrees, separate/outside/no repository, aliases, containment and separators | L1 launch-spelling/CLI controls; inspected platform-specific cases and previous remote record | No new cross-OS claim or readiness gate |
| 6: Shell spelling, absolute arguments and approval parity | L1 argument-recording fixtures and public command discovery | Bound controls pass; wrong default approves neighbor under R4-F1 |
| 7: Structured persistence and reread | L1 actual writes/rereads in `file_value_effects` | Existing controls pass |
| 8: Printed frontmatter and deliverables inside data reports | L1 actual CLI report/output tests | Existing controls pass |

Inspected consolidated target/module declarations and features. These tests compile and are selected by L1. The requirements concern data and filesystem behavior; none needs a terminal encoder, rendered-glyph capture, keyboard injection, or browser verification.

### Input robustness matrix

The repair transfers parsed values and changes default/schema selection; it adds no file-format loader or field-shape validator. Markdown/template grammar is excluded by the matrix instructions. The defensive config-array traversal changes no configuration field's admission rule. Checked the changed paths for permissive parsing smells: their `.ok()` operations decline a file projection, not malformed document admission. R4-F1 demonstrates why that declined projection must not silently replace the declaring-context verdict.

For the actual default decision, absence and explicit null both take the schema default by contract; both reproduce R4-F1. The existing default suites cover wrong types and explicit empty values through the shared validator. Existing loader admission is unchanged; duplicating every field/format combination would not test a new decision.

### Reported slow tests

No new readiness finding is raised for these previously reported tests. Two attempts for the shared default-plan cost are recorded in review-1/review-3: synchronization/scratch-memory changes measured 11.83 s without improvement and were reverted; cheaper fixtures still measured 8.9 s, while a Markdown sequence alternative was refused. No third attempt was made.

| Test in claudine-cli::l1, Linux | Earlier alone / module or package | Review-3 slice | Review-4 slice |
| --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | 11.8 s / 13.1–16.5 s | 13.425 s | 13.928 s |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | 9.4 s / 13.3 s under load | 11.185 s | 10.659 s |
| `preflight_execution_parity::a_task_files_inline_body_step_runs_its_approved_command` | About 7.2 s; alone/package split unrecorded | 7.572 s | 8.433 s |
| `preflight_execution_parity::a_task_files_inline_body_step_refuses_an_unapproved_command_before_the_run` | About 7.2 s; alone/package split unrecorded | 8.068 s | 7.522 s |

Earlier recorded results remain reports, not new measurements:

- Linux DMLS: the latest repair reports eight tests at 5.0–5.6 s in-package, listing five that measured 3.9–4.6 s together alone: `registered_error_codes::container_events::reads::{catalog_file,group_file}`, `claudine_task_guards::task_guards_root_block`, `claudine_schema_discovery::a_registered_root_union_keeps_its_editor_declarations`, and `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key`. Three identities and complete before/after figures are absent. Older Linux reports name `claudine_task_guards::{task_guards_root_literal,task_guards_inline_sequence,a_misplaced_group_when_stays_unknown,task_guards_root_folded}`, `claudine_schema_discovery::trigger_payload_properties_hover_without_a_schema`, and `registered_error_codes::container_events::reads::{task_file,inline_sequence}` at 5.0–6.5 s; these overlap the same families, with no new attempt claimed.
- Linux Claudine: the latest full run reports 572 slow tests, within the earlier 526–921 range under load. The two named file-value tests above measured 12.6/10.6 s there. Older reports name `task_input_precedence::{a_present_setter_target_outranks_a_missing_task_file_with,a_missing_setter_target_outranks_a_task_file_with,a_task_file_with_decides_without_a_setter}` at 8.0–8.8 s, `dry_run_body_mode::{admitted_standalone_task_group_registers,standalone_task_group_conflict_precedes_competing_group}` at 11.2/10.9 s in-package and 8.9 s alone, and `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::start::matching` at 10.0 s in-package and 8.2 s alone. Complete identities/timing splits for the aggregate are unrecorded.
- Linux provenance: `with_file_provenance::a_task_file_with_resolves_from_the_task_file_in_another_directory` was previously reported at 3.9–5.7 s, without a complete alone/package split. No new attempt or timing is claimed.
- Native Windows: `claudine_editor_parity::depth4_start_then_branch_hovers_generated_verbs_and_parameters` previously timed out at 16.7 s in-package and passed alone at 6.56 s. The latest repair names six claudine-cli cases: `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::initialize::matching` (35.2 s), `a_task_file_group_s_events_reach_the_following_sibling::{initialize,start}::matching` (31.1/33.4 s), the two inline-list file-value tests above (35.4/43.1 s), and `task_input_precedence::a_present_setter_target_outranks_a_missing_task_file_with` (33.6 s). No new remote attempt is claimed.
- WSL2: the latest repair reports `shared_type_validation_baseline::shipped_routes::standalone_task_invalid` at 33.5 s. An older report counted 12 other slow tests without complete identities or timings. Earlier cross-OS counts and gaps remain as recorded; this review made no remote speed attempt.

## Implementation record corrections

Corrected four stale current-behavior statements in the implementation log and added a dated review-4 note. Referenced sequence rows and lifecycle preflight now retain bindings; their old Phase 4/5 gaps are historical. The imported-default summary now distinguishes the verified target-origin repairs, the still-failing enforced CLI match, and the two new sibling defects. These factual corrections are not findings or human-review requests. The spec was not edited.


## Repair

> **started at:** 2026-12-15T20:09:16-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Enforced root-union matches still reject imported defaults in CLI composition. Class: a verdict that re-judges an already-filled or bound default sees only its absolute operand and loses the declaring context its first selection used. Sweep: `with_supplied_occurrences` 8, `.operands(` 6, `declared_default_view(` 2, `validate_completed(` 4, `validate_stored(` 5, `run_root_pipeline_collecting(` 6 hits | fixed | Enforced root-union matches of imported defaults compose through `md compose`, `md validate refs`, Claudine compose, dry run and sequence. Nested and single-schema matches remain suggestion-only (R3-F1.31 nested shape). No doc change needed: `darkmatter/docs/inline/schema-validation.md` already states that defaults, union arms and `match()` resolve from the declaring schema file. All children closed |
| R3-F1.17 | Actual `md compose`, imported scalar default under an enforcing root union: exit 0, declaring file | fixed | Actual-CLI `file_value_cli::file_value_enforced_match_imported_scalar_default` (exit 0, `SPEC=types/note.md`); library `file_value_composition::file_value_enforced_match_scalar_approved` was red with `"types/note.md" is not of type "number"`. Reverting the `preflight_source` move turns 6 of 18 new tests red |
| R3-F1.19 | Claudine compose completion/launch, same default: launch with `spec=types/note.md` | fixed | Claudine fake-provider `file_value_contract::file_value_an_enforced_match_default_launches_from_its_declaring_file`: red first in `post_shell_validate`, then `output/invalid-value` at completion; green after both fixes |
| R3-F1.24 | Actual `md compose`, imported file-list default under an enforcing root union: exit 0 | fixed | Library `file_value_enforced_match_list_{direct,approved}` (approved was red); CLI `file_value_enforced_match_imported_list_default` |
| R3-F1.25 | Actual `md compose`, root union declared in referenced `types/schema.yaml`: exit 0 | fixed | Library `file_value_enforced_match_referenced_{direct,approved}` (approved was red); CLI `file_value_enforced_match_referenced_root_union` |
| R3-F1.26 | Public composition, imported scalar: stays clean | clean | `_direct` rows of all six `match_cases!` shapes pass (public `compose_with`) |
| R3-F1.27 | Public shell preflight and reference CLI: stay clean | clean | `file_value_enforced_match_default_passes_preflight_and_reference_validation` (empty approval set, valid references); CLI `file_value_enforced_match_default_passes_reference_validation` (`md validate refs`) |
| R3-F1.28 | Schema-validation CLI, scalar/list/referenced root: stays exit 0 | clean | `md schema validate` runs in every CLI `match_accepted!` row; `^schema_validate::` + `required_defaults::` 89/89 |
| R3-F1.29 | Inline root-union default beside the receiver: stays exit 0 with `docs/note.md` | clean | Library `file_value_enforced_match_inline_*` and CLI `…_inline_default` print `SPEC=docs/note.md` |
| R3-F1.30 | Single-schema imported default: stays exit 0 with `types/note.md` | clean | Library `file_value_enforced_match_single_*` and CLI `file_value_single_schema_imported_default` |
| R3-F1.31 | Enforced nonmatching control: validation and composition still refuse | clean | `file_value_enforced_match_refuses_a_note_outside_its_glob` (scalar and referenced refuse in both run modes; the suggestion-only nested shape composes); CLI `…_refuses_a_declaring_note_outside_its_glob`: validate and compose exit 1 |
| R3-F1.32 | Claudine sequence, same imported scalar as a prompt task: successful task | fixed | Claudine `file_value_contract::file_value_an_enforced_match_default_runs_as_a_sequence_task` |
| R3-F1.33 | Editor/early schema-only verdicts on the raw default: keep selecting from the declaring file | clean | Existing editor/early controls pass: `required_defaults::` and `^schema_validate::` 89/89 |
| R3-F1.34 | Found by sweep: `preflight/collect.rs` `collect_effects` nested pipeline re-judges the already filled default with an empty `filled` list (the CLI/Claudine failure point) | fixed | Root cause was beyond the review's diagnosis: the gate's nested pass replaced `options.file_values` (`install_files`) and received a source whose default was already filled. `preflight_source` is now captured before `materialize_document_files` (`pipeline/mod.rs`), so the nested pass fills and binds the default from its declaring file. Alternative rejected: merging outer bindings into the nested pass, which could keep stale bindings for leaves it rewrites. Proven by the `_approved` rows and the revert experiment |
| R3-F1.35 | Found by sweep: `schema_validation.rs` `operand_view` installs the absolute operand but not the binding's context as a supplied occurrence | fixed | `operand_view` returns `OperandView { view, bound }`; bound leaves' contexts are supplied occurrences. `file_value_copy_of_a_bound_default_is_matched_from_its_declaring_file` red with that fix disabled |
| R3-F1.36 | Found by sweep: `schema_validation.rs` `declared_default_view` rebuilds the declaring context only from this pass's `filled` defaults | fixed | New `verdict_view` combines operand view, bound occurrences and the declared-default view, so bindings supply the declaring context in every pass; covered by the `_approved` rows |
| R3-F1.37 | Found by sweep: Claudine `post_shell_validate` completed-value judge (`schema/mod.rs`) judges bound operands without their origin | fixed | Claudine `post_shell_validate` judges via new public `EffectiveSchema::with_file_values(&FileValueBindings)`; covered by R3-F1.19/.32 tests |
| R3-F1.38 | Found by sweep: Claudine `launch_control_refusal` uses the same operands + `validate_completed` pattern | fixed | `launch_control_refusal` judges with `with_file_values`. No observable failure (only Claudine-owned keys are reported and they are declared alike in every arm); kept so every completed-value verdict follows one rule. `file_value_an_enforced_match_default_passes_the_{compose,sequence}_dry_run` pass |
| R3-F1.39 | Found by sweep: Claudine `completion.rs` `evaluate_completion` judges completed frontmatter without operands or origins | fixed | Observable: once `post_shell_validate` was fixed, compose and sequence failed with `output/invalid-value` at completion. `CompletionContext::file_values` added; `evaluate_completion` judges bound operands under `with_file_values`, and drops a binding whose leaf an inline artifact rewrote (`leaf_at`). Unit test `completion::tests::a_bound_imported_default_is_matched_from_its_declaring_file` (bound satisfied, unbound refused); `loop_control.rs` passes the live bindings |
| R3-F1.40 | Found by sweep: coercion `accepts_as_is` check in `run_with_registry` sees only the operand view (latent; structural fallback masks it) | fixed | Coercion now judges with the same occurrences. `file_value_bound_default_selects_the_arm_conversion_uses` (`count: "5"` → 5) passes with and without the change, because coercion falls back to the structural plan; kept so the shortcut and the verdict agree |
| R3-F1.41 | Found by sweep: `DocumentFiles::materialize` later calls choose a root-union arm for an already bound default from the document (latent) | fixed | `document_files.rs` records the context of already bound leaves (`leaf_origins`). `file_value_bound_default_keeps_its_arm_for_a_later_eager_leaf` stayed `./other.md` until then |
| R3-F1.42 | Found by sweep: `validate_typed_shell_values` has no operand or declared-default view (filtered to shell-result keys) | fixed | A real defect, not clean: `file_value_typed_shell_value_is_judged_under_the_bound_defaults_arm` failed with `true is not of type string` until `validate_typed_shell_values` judged through `verdict_view` |
| R3-F1.43 | Found by sweep: `PromptView::Composed` (`md schema validate` of composed output) judges stored spelling without bindings | clean | A saved composed copy carries no binding and no default applies, so it is judged from its own spelling beside itself, the spec's stated known limit for printed copies. Behavior unchanged |
| R4-F1 | A receiver-side neighbor makes an invalid eager default succeed. Class: a failed eager resolution of a schema default is silently declined, so a later validator re-judges the same relative text from the receiving document. Sweep: `select_default_leaves\|select_default_files\|declared_default_view` 8 hits (3 defs, 3 calls), `DocumentFiles::materialize` 5 callers | fixed | A file-sourced eager default that selects no regular file is now bound to its declaring context and judged there, so every consumer that runs the shared verdict refuses it. Docs: `darkmatter/docs/inline/schema-validation.md` and the darkmatter compose repo skill. All children closed; R4-F1.16 records a disputed plain-leaf editor expectation |
| R4-F1.1 | Mapping materialization, plain/union leaf, receiver-only note: refuse | fixed | New `declared_note_cases!` rows (`NoteLookup` receiver-only), mapping × plain/union: refused, no binding; each red with the fix disabled |
| R4-F1.2 | List traversal: refuse | fixed | Same matrix, list shape × plain/union, red before |
| R4-F1.3 | Dictionary traversal: refuse | fixed | Same matrix, dictionary shape × plain/union, red before |
| R4-F1.4 | Root-pattern traversal: refuse | fixed | Same matrix, root-pattern shape × plain/union, red before |
| R4-F1.5 | Object-union selection: refuse | fixed | Same matrix, object-union shape × plain/union, red before |
| R4-F1.6 | Root-union selection: refuse | fixed | Same matrix, root-union shape × plain/union, red before |
| R4-F1.7 | Referenced-schema default: `md compose` / `md schema validate` refuse | fixed | `refused_note_cases!` referenced row; CLI `schema_validate_refuses_a_default_whose_note_is_only_beside_the_receiver` includes the referenced plain case |
| R4-F1.8 | Trigger default: refuse | fixed | `refused_note_cases!` trigger row |
| R4-F1.9 | Newly matched trigger: refuse | fixed | `refused_note_cases!` newly-matched-trigger row |
| R4-F1.10 | Directory at declaring target, regular file at receiver: refuse non-file target | fixed | Declaring-directory rows (a folder at `types/note.md`, file beside receiver): mapping plain/union and root-union union refused |
| R4-F1.11 | Written null instead of absent leaf: apply default, then refuse | fixed | Written-null row refused from `types/`. The problem is located at the author's `null` key, not attributed to the default, because `applied_defaults` excludes defaults that replace a written null; compose and `md schema validate` agree |
| R4-F1.12 | Early and body readers (frontmatter copy, `absolute()`, transclusion): no successful composition | fixed | Transcluded row: the matrix document reads the frontmatter copy, `absolute()` and `::file`; composition refuses |
| R4-F1.13 | Reference graph and validation: refuse before following the neighbor | fixed | Reference-graph test (`validate_references` with composition) refuses and never visits `docs/note.md` |
| R4-F1.14 | Shell preflight: refuse; no candidate from the neighbor | fixed | `compose_preflight` test: the refused default offers no `echo neighbor` approval candidate |
| R4-F1.15 | `md schema validate`: exit 1, attributed to the default | fixed | Actual CLI `schema_validate::schema_validate_refuses_a_default_whose_note_is_only_beside_the_receiver`: exit 1, `problem.default.value == ./note.md`, message resolves from `…/types` |
| R4-F1.16 | DMLS diagnostics: diagnostic identifying the invalid default | fixed | Union leaf: DMLS `required_defaults::an_imported_file_default_missing_beside_its_type_file_ignores_the_receivers_note` reports one default-attributed diagnostic at `Paths@./types/types.yaml`, with and without the receiver's note. The plain-leaf part of the expectation is disputed: DMLS deliberately leaves a missing eager file to `md` for authored values and defaults alike (existing `an_unresolvable_file_default_is_attributed_to_its_declaration` asserts no editor error for a missing eager default), and the review accepted the missing-everywhere default under that contract (R4-F1.23). The plain leaf now gets exactly that treatment instead of being silently valid; the spec requires `md` to refuse it, which it does. I tried exempting defaults from the DMLS suppression and reverted it, because it broke that established contract |
| R4-F1.17 | Claudine prompt/container pre-validation: refuse | fixed | `composition::schema::defaults_tests::an_imported_file_default_missing_beside_its_declaring_file_is_not_accepted` (plain/union × prompt/container): pre-validation does not accept the default; the optional `/paths/spec` is dropped |
| R4-F1.18 | Claudine status: invalid default | fixed | Same test: status `Invalid` |
| R4-F1.19 | Claudine launch-control verdict: default not accepted as valid | fixed | Same test: no launch-control default survives |
| R4-F1.20 | Claudine compose, fake provider: refuse before launch | fixed | `file_value_contract::file_value_a_compose_default_missing_beside_its_declaration_never_reads_the_receivers_note`: Claudine compose warns that the schema default was dropped and the fake provider's prompt never contains the neighbor. Decision: Claudine's existing rule for an invalid optional property is drop-with-warning, not refusal; `paths` is optional, so the default is not accepted and nothing reads the neighbor, which removes the harm without a new Claudine-only refusal rule |
| R4-F1.21 | Claudine sequence: refuse before task launch | fixed | `file_value_contract::file_value_a_sequence_default_missing_beside_its_declaration_never_reads_the_receivers_note`: the prompt task refuses before the provider prompt |
| R4-F1.22 | Valid controls (declaring-only, both-neighbor; six shapes, two leaves): declaring file selected | clean | All 36 existing valid-default `declared_note_cases!` controls pass after the change |
| R4-F1.23 | Missing-everywhere control: refused and attributed to default | clean | `file_value_imported_default_selecting_no_file_is_still_attributed_to_the_default` passes; R4-F2 string-arm tests also pass |
| R4-F1.24 | Repository-rooted missing `&/types/note.md`: refused | clean | Rooted rows refuse; the union rooted row also refused before the fix (`&/` resolves the same from either file) and is kept as a control |
| R4-F1.25 | Found by sweep: `schemas/mod.rs` `default_file_operand` collapses missing/non-file with not-applicable (pending, URL) into one `None` | fixed | `default_file_operand` returns `DefaultFile { Selected, Unselected, NotLocal }`; templates and URLs stay `NotLocal` |
| R4-F1.26 | Found by sweep: `schemas/mod.rs` `validate_instance` judges the raw candidate with document anchors when no occurrence was recorded | fixed | `select_default_files` binds `Unselected` leaves to their declaring context (text unchanged, outside `retain_selected_defaults`); Simplified Schema's `darkmatter-file` format check (`format.rs`) and problem collection (`validate.rs` `text_occurrence`/`reported_occurrence`) resolve a bound value from its own context. Caveat: `text_occurrence` matches by the borrowed string's address (jsonschema 0.55 passes the stored string); the R4-F1 tests fail if that ever changes |
| R4-F1.27 | Found by sweep: `DocumentFiles::select` declines silently on parse/URL/`selected_local_target()` | fixed | The composition verdict now refuses the unselected default through the bound context; `DocumentFiles::select` still declines, but nothing downstream accepts the raw text (matrix + preflight + graph tests) |
| R4-F1.28 | Found by sweep: `defer_schema_verdict` inserts the raw default without a verdict (Claudine deferred passes); the terminal pass must refuse | fixed | Covered by R4-F1.20 and R4-F1.21: Claudine's terminal pass does not accept the deferred default |
| R4-F1.29 | Found by sweep: refusal detail `resolution.base_dir` / `resolved_from` names the receiver folder; should name the declaring folder | fixed | Matrix and CLI tests assert the resolution folder is `…/types` |
| R4-F1.30 | Found by sweep: `declared_default_files` judges `Embedded` schema-source defaults from the receiver | clean | `SchemaSourceId::Embedded` names no file on disk by contract, and no shipped or registered schema declares an eager-file default, so the receiver is the only context available |
| R4-F2 | An unselected file arm changes validation of a plain-string default. Class: a schema search treats an eager-file marker in any union alternative as authority to replace a value before the applicable alternative is known. Sweep: `declares_eager_file_at` 1 def/1 caller, `eager_leaves_below` 2 callers, `select_default_files` 2 callers, `fragments_below(` 2 outside callers | fixed | `rewrite.rs` `retain_selected_defaults` keeps a replacement only where the arm-selecting walk, judged from the declaring origins, reaches the leaf through a selected eager-file arm, and restores the rest to a fixed point. Used by `select_default_files` and `select_default_leaves`. Decision: replace-then-confirm rather than judging arms before replacement, because a file arm often accepts only the replaced path (existence and `match()` resolve from the declaring folder). Docs: `darkmatter/docs/inline/schema-validation.md`, darkmatter and simplified-schema repo skills. All children closed |
| R4-F2.1 | Root-union verdict, discriminator selects text: accept raw string | fixed | `file_value_composition::file_value_text_default_root_union_with_note` (red before: "longer than 12 characters") |
| R4-F2.2 | Object-union verdict: accept | fixed | `file_value_text_default_object_union_with_note`, red before |
| R4-F2.3 | List-item union: accept | fixed | `file_value_text_default_list_with_note`, red before |
| R4-F2.4 | Dictionary-value union: accept | fixed | `file_value_text_default_dictionary_with_note`, red before |
| R4-F2.5 | Root-pattern union: accept | fixed | `file_value_text_default_root_pattern_with_note`, red before |
| R4-F2.6 | Referenced schema: accept | fixed | `file_value_text_default_referenced_with_note`, red before |
| R4-F2.7 | Trigger schema: accept | fixed | `file_value_text_default_trigger_with_note` passes; its red run was not observed (fail-fast stopped earlier) |
| R4-F2.8 | Schema CLI, receiving shapes: exit 0 | fixed | Six actual-CLI tests `schema_validate::schema_validate_accepts_a_text_default_under_*` (root, object, list, dictionary, root pattern, referenced) run `md schema validate` and `md compose`, exit 0; proven red with the fix disabled. Trigger shape covered at L1 library level |
| R4-F2.9 | DMLS: no diagnostic | fixed | DMLS `required_defaults::an_imported_text_default_under_a_selected_text_arm_stays_a_string`; red before with the absolute-length diagnostic |
| R4-F2.10 | Claudine status: valid/defaulted | fixed | `composition::schema::defaults_tests::an_imported_text_default_under_a_selected_text_arm_stays_a_string`, prompt and container modes: status not Invalid (red before) |
| R4-F2.11 | Claudine launch-control defaults: keep the default | fixed | Same test: `controls.defaults` keeps `paths.spec = ./note.md`, zero refusals |
| R4-F2.12 | Claudine pre-validation: accept without losing the default | fixed | Same test: `pre_validate` succeeds and drops no optional value |
| R4-F2.13 | No selected file exists: still accepted | clean | Seven `file_value_text_default_*_without_note` variants pass before and after |
| R4-F2.14 | No alternate file declaration: still accepted | clean | `file_value_text_default_no_file_arm_with_note` passes |
| R4-F2.15 | Authored-value control: still accepted | clean | `file_value_text_default_authored_with_note` passes |
| R4-F2.16 | Inline-default control: still accepted | clean | `file_value_text_default_inline_with_note` passes |
| R4-F2.17 | Found by sweep: `DocumentFiles::select_default_leaves` feeds the arm-selecting walk an instance with unselected replacements, which can reject a selected non-file arm and drop its other bindings | fixed | `select_default_leaves` now records only walk-confirmed leaves. `file_value_selected_text_arm_keeps_its_other_eager_binding`: the text arm's own `other: file(eager)` stays bound to `docs/other.md`; red with only this half of the fix disabled |
| R4-F2.18 | Found by sweep: `SuppliedLeaf::selection` (caller-supplied values, `fragments_below` over every fragment) uses the same any-alternative pattern | fixed | Affected: `md compose doc.md paths.spec=./note.md` under a discriminated file/text union failed max(12). `SuppliedLeaf::selection` now counts only the arms that accept the held value (all arms when none accepts, as before). `compose_setters::a_setter_string_under_a_selected_text_arm_stays_a_string` covers nested, whole-key and `--set` JSON setters, plus a `kind=file` control that still binds |
| R4-F2.19 | Found by sweep: tuple (`prefixItems`) position eager defaults must keep their current replacement if the repair confirms by the arm walk | fixed | `file_value_imported_tuple_position_default_resolves_from_its_declaring_file` (shadowed lookup) selects `types/note.md`; before the repair it stayed `./note.md`, unbound (see the two late rows below) |
| R4-F2.20 | Found late: Simplified Schema `resolve.rs` `atom_default_files` had no tuple arm, so a default at a tuple position lost its declaring file and resolved from the receiver | fixed | Tuple positions are now keyed by index; covered by `file_value_imported_tuple_position_default_resolves_from_its_declaring_file` |
| R4-F2.21 | Found late: `Walk::shape` ignored `prefixItems`, so composition never bound an eager file at a tuple position | fixed | `Walk::shape` follows `prefixItems`; same test |
| R4-F1.31 | Found late: A failed union leaf reports the union's general `ConstraintViolation` without `file_reference` (also true for the missing-everywhere default before this cycle) | clean | The refusal and its default attribution are present; the union arm's problem has always lacked a file reference. Tests require `file_reference` only for plain leaves; no spec sentence requires a file-reference detail on a union problem |

> **inventory complete:** 74 rows

### Outcome

**Complete.** Elapsed: 4 h 27 min (2026-12-15T20:09 to 2026-12-16T00:36).

Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. The plain-leaf editor expectation in R4-F1.16 is disputed within an otherwise fixed child; its row gives the missing authority.

Open finding or child IDs: none.

Final verification (Linux unless noted):

| Command | Result |
| --- | --- |
| `just test` in `simplified-schema/` | 2857 + 2370 passed, none slow |
| `just test` in `darkmatter/` | 21718 passed, 10 skipped; 7 slow in `darkmatter-lsp` (5.06–6.08 s): `claudine_task_guards::{task_guards_group,task_guards_inline_sequence,task_guards_nested_lifecycle}`, `lifecycle_host_profile::resume_pacing::{resume_completes_delay_backoff_and_backoff_values,a_malformed_resume_delay_is_flagged_at_its_delay_key}`, `registered_error_codes::container_events::reads::{inline_sequence,task_file}`, none touched by this cycle |
| `just test` in `claudine/` | 18249 passed; 545 slow, within the 526–921 range earlier records give under load. Run before the last Simplified Schema type refactor and the test split; afterwards the `file_value_contract`, `defaults_tests` and `completion` slices passed (75 tests) |
| `just lint` in all three areas | exit 0 (claudine re-run after the test split) |
| `just check-tier-coverage` darkmatter, claudine, simplified-schema | 0 stranded |
| `just cross-check` macOS: simplified-schema, darkmatter, darkmatter-cli, darkmatter-lsp, claudine, claudine-cli | all passed (2857, 15482, 3477, 2740, 8392, 9535); 110 slow in claudine-cli |
| `just cross-check` Windows, same six packages | all passed except one darkmatter-lsp timeout (`claudine_schema_discovery::markdown_states_whole_list_observation`, LSP receive timed out at 10 s), which passed alone (5.08 s): load-sensitive, not touched by this cycle. Slow: 2159 claudine-cli, 88 darkmatter-lsp, 15 darkmatter-cli, 13 claudine, 3 darkmatter |
| `just cross-check` WSL2, same six packages | all passed except one darkmatter-lsp timeout (`registered_error_codes::container_events::judged::task_file`), which passed alone (3.22 s): load-sensitive. The first simplified-schema and claudine-cli runs never reached tests (a stale `target.hold` and a full disk); after `just sweep build-wsl` freed 27 GiB both passed (2857; 9536 with 1729 slow). The host's scheduled sweep cannot start (its runner path is missing) |

Slow tests added by this cycle (every new Darkmatter test is under 0.8 s; on Linux the slowest new Claudine CLI test is 3.1 s):

| Test (`claudine-cli::l1 file_value_contract::`) | Windows before (package run) | Attempt 1: one test per command | Attempt 2: measured alone |
| --- | --- | --- | --- |
| `file_value_an_enforced_match_default_passes_the_{compose,sequence}_dry_run` (was one test looping over both) | 9.07 s (WSL 5.90 s) | compose 4.32 s, sequence 6.36 s | not repeated |
| `file_value_a_{compose,sequence}_default_missing_beside_its_declaration_never_reads_the_receivers_note` (was one test looping over both) | 7.67 s | compose 3.43 s, sequence 6.38 s | not repeated |
| `file_value_an_enforced_match_default_runs_as_a_sequence_task` | 6.59 s | 7.03 s | 5.43 s |

All three still-slow tests are Windows-only and each makes a single `claudine sequence` spawn. Existing tests that spawn the same sequence on the same fixture cost the same on Windows: `file_value_an_imported_union_default_passes_sequence_preflight` 5.56 s, `file_value_a_default_below_a_sequences_default_values_container_is_bound_before_its_readers` 6.02 s. The cost belongs to the Windows sequence path, so no third attempt was made. Earlier slow reports in this review stand; `file_value_an_inline_lists_call_{approves_the_bound_file,supplies_its_body_steps_input}` measured 12.5/10.2 s on Linux again.
