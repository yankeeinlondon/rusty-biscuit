---
$schema: feature-review.yaml
ready: false
findings:
  - id: R6-F1
    priority: medium
    description: Nested defaults report the schema location of an unselected alternative
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: true
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-16T10:43:15-08:00"
spec: 2026-12-05-repo-relative-file-values/spec.md
implemented: true
description: "A **fix** review of `2026-12-05-repo-relative-file-values/spec.md`"
fix: 2026-12-05-repo-relative-file-values/review-6.md
previous: 2026-12-05-repo-relative-file-values/review-5.md
next: 2026-12-05-repo-relative-file-values/review-7.md
implemented-by: claude/opus
repaired-on: "2026-12-16T10:56:49-08:00"
---

# Review of repository-relative file values

The fix is **not production ready**. The previous review's wrong-file
reproductions are fixed: a selected alternative now supplies its own default's
file, including through whole-file schema references, conversion, validation,
approvals, editor diagnostics, and Claudine launches.

One narrower sibling remains. A nested default can report the lowered-schema
location of the first alternative while correctly reporting the second
alternative's declaring file. This affects the default records and error
metadata; the reviewed cases still select the correct file and correctly
accept or refuse it. No author decision is needed.

## Previous Finding Verification

Read the previous reviews and their repair records. None contains a human
ruling. Review-1's R1-F1–R1-F4, review-2's R2-F1/R2-F2, review-3's R3-F1,
and review-4's R4-F1/R4-F2 were already closed by subsequent verification;
no earlier blocked or unresolved finding remains to carry forward.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R5-F1 — Union defaults lose the selected declaration's file origin | All 35 ledger rows: parent and R5-F1.1–.34, including additional conversion, schema-location, layering, artifact, and fallback controls | **verified fixed** | Re-ran the public composition, CLI, editor, Claudine validation/status/launch-control, provider-launch, and sequence regressions. Inspected each additional source invariant listed below. The original direct-property schema-location test passes for both alternatives. | None of the required reproductions. R6-F1 is a newly found sibling of .29: its discriminator is outside the default's immediate containing object. It is not a partial repair of the original direct-property reproduction. |

The following inventory checks every child, including those the repair
marked clean. Passing test assertions and source invariants supply the
evidence; the repair's completion flags do not.

| Required children | Verification evidence |
| --- | --- |
| R5-F1.1 | Imported scalar defaults in inline root alternatives bind the selected first/second note in `file_value_union_default_resolves_beside_the_matched_arms_declaration`. |
| R5-F1.2–.6 | The same test checks object, list, dictionary, root-pattern, and tuple shapes, asserting each selected absolute entry. The no-receiver-note test also checks their displayed spellings. |
| R5-F1.7 | Referenced root schema with imported alternatives selects the corresponding note, with and without a receiver note. |
| R5-F1.8 | The trigger-union regression passes for both selected alternatives. |
| R5-F1.9–.11 | Both whole-file readers and mixed inline/file-reference alternatives pass with and without receiver notes. The inline first alternative correctly uses the document's own note. |
| R5-F1.12 | Removing only the unselected first note still accepts the second; removing the second refuses and names `second/types.yaml`. |
| R5-F1.13 | Actual `md schema validate --output json` accepts the present second note and refuses its absence, naming its declaration. |
| R5-F1.14 | Actual `md compose` prints `second/note.md` and reads the second note's distinct body. |
| R5-F1.15 | Public preflight offers exactly `echo second`. |
| R5-F1.16 | Reference validation reports the second note's broken link, never the first's. |
| R5-F1.17 | The actual DMLS protocol regression accepts the selected present default and attributes a missing selected default to its own file. |
| R5-F1.18–.20 | Claudine's prompt and container regressions keep the valid default, report valid/defaulted status, and retain it in launch controls. Their missing-selected-note converse drops it and reports the second source directory. |
| R5-F1.21–.22 | Actual Claudine compose and sequence regressions deliver the second note's spelling and body to the fake provider. |
| R5-F1.23 | Every tagged shape's first-alternative control passes. |
| R5-F1.24 | Single-import, inline-default, declaring-only, and enforced-match controls pass in the composition and CLI slices. |
| R5-F1.25 | Ordinary-string defaults remain text; nested, whole-key, JSON, and computed setters preserve the appropriate bindings. |
| R5-F1.26 | Copied-default, later-leaf, conversion, typed-shell, and Claudine completion/launch controls retain the selected identity. |
| R5-F1.27 | The root-pattern trigger refusal test passes. Inspected `build_default_files`: only a document can contribute these root patterns because trigger root admission refuses them, including in alternatives. |
| R5-F1.28 | The discriminator conversion regression passes for both `"1"` and `"2"`; `converted_candidate` reattributes early defaults against the converted candidate. |
| R5-F1.29 | The existing direct-property refusal-location regression and Simplified Schema's equal-default declaration test pass. Inspected the per-plan owner-validator memo. The additional ancestor-discriminator case is R6-F1 below. |
| R5-F1.30 | Inspected the empty provenance initializers for compiled/configuration, shipped, prepared, embedded, and raw-JSON schemas: no on-disk declaring context is discarded at those sites. |
| R5-F1.31 | Claudine's `prepare_registered` explicitly refuses nonempty `contested_defaults` before constructing its artifact record; its reader therefore cannot silently discard such a declaration. |
| R5-F1.32 | `SchemaSource` layering does not supply host file origins; the public Simplified Schema default tests still return `origin: None`. |
| R5-F1.33 | Reviewed the revised source comments, schema-validation topic, and repository skills. Declaring-file selection now matches their descriptions. Their selected-location promise has the narrower defect in R6-F1. |
| R5-F1.34 | The public equal-default test checks the third alternative with no declaration: the first declaration remains the documented fallback. `contested_default_at` retains the same fallback. No accepted fallback decision is reopened. |

## Unblocked Findings

### R6-F1 — Nested defaults report the schema location of an unselected alternative

**Authority: defect and spec.** In the Simplified Schema package,
[`AppliedDefault::pointer`](simplified-schema/lib/src/defaults.rs) identifies
the declaring `default` keyword in the lowered schema, with the selected
alternative determining which equal declaration is reported. The spec also
requires that “diagnostics keep the original origin.” With the realistic
input below, the public result instead names a declaration under an
alternative rejected by `kind: second`. This is the nested sibling of
review-5's R5-F1.29.

**Defect class:** declaration-location selection tests only the default's
immediate containing object and loses the enclosing alternatives that decide
which declaration applies.

A prompt can put a file option inside a configuration object:

```markdown
---
$schema:
  - kind: literal(first)
    options:
      spec: file(eager; default(./note.md))
  - kind: literal(second)
    options:
      spec: file(eager; default(./note.md))
kind: second
options: {}
---
body
```

Save it as `docs/prompt.md` and run:

```sh
md schema validate docs/prompt.md --output json
```

Whether `docs/note.md` exists or not, the default record's
`schema_location` starts with `/anyOf/0/properties/options/`.
It must start with `/anyOf/1/properties/options/`, the alternative selected
by `kind: second`. If the note is missing, the problem's default record and
message repeat the wrong location. With imported alternatives, the report
can pair `second/types.yaml` with the first imported definition's pointer.
DMLS publishes the same inconsistent pair in `data.schema_default`.

In Simplified Schema,
[`property_owner`, `matched_site`, and `finish`](simplified-schema/lib/src/defaults.rs)
retain each declaration's immediate owner and validate only the object
holding the inserted property. Both `options` schemas accept
`{"spec":"./note.md"}`; neither sees the enclosing `kind`. The first owner
therefore wins. The independently preserved declaring-file guards in
[`default_origins`](simplified-schema/lib/src/resolve/default_origins.rs)
do see the enclosing discriminator and correctly choose the second file.
These two independently chosen parts of one origin disagree.

This is medium priority because it needs equal defaults below an enclosing
discriminator and affects diagnostic metadata rather than file access or
acceptance. The original wrong-file failure is fixed. The smallest repair
is to preserve the declaring alternatives when selecting the pointer,
using the default plan's existing branch information. Keep file selection
and the accepted first-declaration fallback; do not add per-consumer
location reconstruction.

The sweep checked the shared planner, both schema-reference readers, every
container projection, and the public records that consume this location.
“Second location” below means the corresponding default keyword under the
selected second alternative, not merely a different string.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F1.1 | Shared public default preparation | Nested object; discriminator in parent | `/anyOf/0/.../properties/spec/default` | Second location |
| R6-F1.2 | Same planner, list traversal | Object default inside `options[0]` | First location under `items` | Second location |
| R6-F1.3 | Same planner, dictionary traversal | Object default inside `options.main` | First location under `additionalProperties` | Second location |
| R6-F1.4 | Same planner, tuple traversal | Object default inside position 0 | First location under `prefixItems/0` | Second location |
| R6-F1.5 | Pattern-key default selection | `options.main: null`, matching `^main$` | First location under `patternProperties` | Second location |
| R6-F1.6 | Catch-all default selection | `options.main: null`, default on dictionary value | First location under `additionalProperties` | Second location |
| R6-F1.7 | Named-type object union | Imported tagged type with `options.spec` | `/$defs/Nested/...` paired with second file | `/$defs/Nested-2/...` paired with second file |
| R6-F1.8 | Named-type list union | Same type in `paths[0]` | First definition's location | Second definition's location |
| R6-F1.9 | Named-type dictionary union | Same type in `paths.main` | First definition's location | Second definition's location |
| R6-F1.10 | Root-pattern union | Same type in root `main` | First definition's location | Second definition's location |
| R6-F1.11 | Tuple-position union | Same type in tuple position 0 | First definition's location | Second definition's location |
| R6-F1.12 | Referenced root schema | `types/schema.yaml` declares the imported union | First definition's location | Second definition's location |
| R6-F1.13 | Inline root alternatives | The prompt above | `/anyOf/0/...` | `/anyOf/1/...` |
| R6-F1.14 | Markdown whole-file alternative reader | Two schema files, each with nested options | `/anyOf/0/...` paired with second file | `/anyOf/1/...` paired with second file |
| R6-F1.15 | Mixed inline/file-reference reader | Inline first alternative, referenced second | `/anyOf/0/...` paired with second file | `/anyOf/1/...` paired with second file |
| R6-F1.16 | Standalone whole-file alternative reader | Referenced union file names both schema files | `/anyOf/0/...` paired with second file | `/anyOf/1/...` paired with second file |
| R6-F1.17 | Trigger payload assembly | Trigger imports the nested tagged union | Public composition refusal names first definition's pointer and second file | Both identify the selected declaration |
| R6-F1.18 | Public composition error attribution | Direct imported nested union, selected note missing | Same inconsistent pointer/file pair | Both identify the selected declaration |
| R6-F1.19 | CLI successful default record | All ten reader/container shapes in .7–.16, notes present | Exit 0; first location in `defaults[]` | Exit 0; second location |
| R6-F1.20 | CLI problem attribution | Selected second note missing | Exit 1; first location in problem/default/message, second file | Exit 1; second location and file |
| R6-F1.21 | Editor diagnostic projection | Nested imported file-or-literal default, selected note missing | `data.schema_default` has first pointer and second file | Selected declaration's pointer and file |
| R6-F1.22 | Control: direct property beside discriminator | Existing R5-F1.29 and equal-default tests | Clean: each alternative reports its own pointer | Preserve this behavior |
| R6-F1.23 | Control: first alternative selected | Each of the ten CLI shapes in .7–.16 | Clean: first location and declaring file | Preserve this behavior |
| R6-F1.24 | Control: file identity and dependent reads | Nested literal, nested-expression, and whole-object-expression inputs, both notes present | Clean: print and transclude the second note | Preserve selected identity |
| R6-F1.25 | Control: absent declaring alternative | Existing third-alternative fallback test | Clean: first declaration's location | Preserve accepted fallback |
| R6-F1.26 | Claudine acceptance/status/launch decisions | Existing selected/missing-note prompt, container, compose, and sequence regressions | Clean: correct file decisions. Source inspection confirms these decisions do not choose a file by `AppliedDefault::pointer`. | Preserve decisions; correct the shared metadata at its producer |
| R6-F1.27 | Claudine launch-control default records | Same nested imported default in prompt and container modes, selected note present | Correct acceptance, but returned defaults pair the first pointer with the second file | Keep acceptance and report the selected declaration’s pointer |
| R6-F1.28 | Structured error/event and rendered repair projections | The attributed default in .18; inspected `SchemaDefaultOrigin::from`, schema event construction, and `schema_default_repair` | They copy the producer’s incorrect pointer into metadata or repair text without another selection | All projections carry the corrected producer location |

The in-process planner probe exercised all six failing container/default
forms and the direct-property control. Actual CLI probes exercised all ten
schema reader/container forms for both discriminators. Separate public
composition, DMLS protocol, and Claudine launch-control probes established
the downstream failures.
The CLI and editor projections pass `AppliedDefault::pointer` through;
neither contains a second declaration selector to repair. Claudine’s
[`authored_launch_controls`](claudine/lib/src/composition/schema/mod.rs)
likewise filters the validation report’s defaults without changing their
provenance; its nested prompt/container reproduction returns the same wrong
pointer while keeping the correct second file.

## Blocked Findings

None. R6-F1 can be repaired within the existing contract.

## Recurrence

R6-F1 is a **sibling missed by review-5's R5-F1.29 sweep**. That repair
checked a default immediately beside the discriminator. It should also have
checked a nested object, list/dictionary/tuple object, and pattern/catch-all
default whose declaring alternative is selected by an ancestor. Those
cases all reach the same incomplete owner-based selection, and the sweep
above includes their readers and diagnostic projections.

This does not reopen the source-context repairs from R3-F1, R4-F1, or
R5-F1's original wrong-file reproductions. The recurring weakness is
reconstructing declaration provenance from a local value after the full
alternative has been selected elsewhere. The requirement has a concrete
boundary: a default's file and lowered-schema location must identify the
same selected declaration. Carry that declaration through preparation
rather than extending immediate-owner guesses. No stronger ambiguity rule
or new syntax is requested.

## Verification and requirement coverage

Used the Darkmatter, biscuit-file, Simplified Schema, Claudine, Rust, Rust
testing, Just, and OS guidance. Execution was on Linux. The temporary probes
were appended to existing declared L1 modules, then all four source files
were restored byte for byte. No production code or spec was edited.

| Spec acceptance criterion | Appropriate level and evidence |
| --- | --- |
| 1 — Git-list spelling and comparisons | L1 public composition and actual CLI tests cover dirty/clean, staged/untracked/source lists, root/subdirectory launches, and implicit/explicit/absolute input forms. |
| 2 — Selected leaf spelling, defaults, unions, eager/lazy rules | L1 composition, CLI, default, setter, conversion, ambiguity, and ordinary-string controls pass. R6-F1 concerns nested default diagnostic locations. |
| 3 — Bound readers, ordinary-string lookup, lazy neighbors, mutation root | L1 public file-read/effect tests pass, including shadowed receivers, missing planned files, containment refusal, stored references, and typed failures. |
| 4 — Inheritance, sequences, isolation, retry/loop reuse, replacement | L1 transclusion/setter tests and actual Claudine fake-provider tests pass for referenced/direct/nested rows, proxy/prep, loop/retry, explicit inputs, isolation, and replacement. Four tests remain slow as reported below. |
| 5 — Checkout identity, outside/foreign files, aliases, separators | L1 composition controls cover linked worktrees, foreign/outside files, no checkout, and Unix symlink boundaries. Reviewed the existing native-Windows assertions and earlier OS evidence; no new remote run is claimed. |
| 6 — Shell arguments and approval parity | L1 CLI argument-recorder and preflight tests pass for launch-root spelling, below-root absolute operands, exact approvals, and lifecycle shells. |
| 7 — Structured persistence and rereads | L1 `file_value_effects` tests pass for unshadowed/shadowed/missing/foreign destinations, subsequent reads, and mutation-root enforcement. |
| 8 — Printed frontmatter and report Markdown | Actual L1 CLI tests pass for both output forms. |

These requirements concern files, schema decisions, and process arguments.
They introduce no terminal input or visual rendering contract requiring L2
or L3.

Passing canonical runs, with overlapping tests intentionally not added into
one inflated total:

| Area and selection | Result |
| --- | --- |
| Darkmatter: selected-union-default composition, CLI, editor regressions | 13 passed; none slow |
| Darkmatter: `file_value_composition`, `file_value_reads`, `file_value_effects` | 166 passed; none slow |
| Darkmatter: `file_value_transclusion`, `compose_setters`, editor `required_defaults` | 183 passed; none slow |
| Darkmatter: file-value CLI, union pipeline, reference baselines, root-pattern trigger admission | 65 passed; none slow |
| Claudine: selected-union-default and enforcing-match validation/launch regressions | 11 passed; none slow |
| Claudine: file-value CLI contract and provenance tests | 78 passed assertions; four slow |
| Simplified Schema: public required-default and supplied-occurrence controls | 94 passed; none slow |
| `just check-tier-coverage` for Darkmatter, Claudine, Simplified Schema | Zero stranded tests in each area |

Darkmatter and Claudine runs used `just test-slice`. Simplified Schema's
recipe does not support that wrapper, so its existing canonical `_test`
recipe was narrowed with `BISCUIT_TEST_NARROW` and the normal
`work-counters,terminal` features. Inspected consolidated module/target
declarations and recipe features: the relevant tests compile and run at L1.

The deliberately failing planner, public composition, editor, and Claudine
launch-control probes completed in 0.011 s, 0.091 s, 0.166 s, and 0.230 s
respectively. They establish
R6-F1 and are not counted as passing validation. An initial planner probe
also tried scalar array-item defaults, which this engine does not insert;
those rows were removed from the probe and are not findings or claimed
coverage of this defect. The final planner sweep used supported inserted
defaults only.

### Input robustness matrix

This repair changes provenance for already parsed schema defaults, not a
file-format loader or configuration-field validator. Schema/template grammar
changes are outside the requested matrix. No new format/field-shape matrix
is required. Checked the relevant default/origin/materialization paths for
`serde(default)`, permissive optional fields, string-filtering reads,
`unwrap_or_default()`, and discarded parse results. No additional malformed
configuration admission defect was established. The existing public default
tests retain the intentional absent/null defaulting rule.

### Reported slow tests

These tests remain reports, not new findings. Review-1's repair records two
attempts on the shared default-plan construction cost: plan synchronization
and scratch-memory changes measured 11.83 s without improvement and were
reverted; cheaper task fixtures still took about 8.9 s, while a Markdown
sequence alternative was refused. Review-5 also records memoizing owner
validators and A/B measurements showing the remaining shared cost existed
without its new origin paths. No third structural speed repair was made.

| Test in `claudine-cli::l1` | OS | Earlier alone / module or package evidence | This review's 78-test slice |
| --- | --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | 11.8 s alone; 13.1–16.5 s in-module before attempts; 12.407 s in review-5; repair's latest slice 13.05 s | 17.161 s |
| `file_value_contract::file_value_an_inline_lists_call_supplies_its_body_steps_input` | Linux | 9.4 s alone; 13.3 s under load; 9.942 s in review-5; repair's latest slice 11.20 s | 12.441 s |
| `with_file_provenance::file_value_an_inline_nested_list_inherits_the_documents_binding` | Linux | Same container/default-plan family; earlier repair does not give an individual alone/package timing pair | 5.049 s |
| `with_file_provenance::file_value_rows_owned_by_a_root_reference_keep_the_documents_binding` | Linux | Same container/default-plan family; earlier repair does not give an individual alone/package timing pair | 5.419 s |

Missing historical individual figures are stated here rather than treated
as a new readiness defect. These are slice measurements, not a fresh full
package run. The prior record also reports 36 Linux DMLS tests and 976
Claudine tests slow across its runs (960 in the last full Claudine run),
with the named editor and task families listed in review-5. That population
was not rerun in full here. Its repaired hop-limit regression measured
2.4/2.8 s after memoization; A/B controls measured 1.37/1.37 s,
6.9/6.9 s, and 8.1/8.1 s. Earlier native-Windows slow tests and Windows/WSL
LSP harness timeouts remain historical reports; cross-OS proof is left to CI.

## Implementation record corrections

Corrected the implementation log's two current-status statements that still
said selected second alternatives and whole-file union alternatives bind
the wrong file. Passing original regression tests and independent CLI
probes establish that these statements are now false. The dated review-6
note distinguishes the repaired file origin from the remaining nested
schema-location defect. Historical phase and OS results remain historical.
These corrections are not findings or human-review requests.

## Repair

> **started at:** 2026-12-16T10:56:49-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R6-F1 | Nested defaults report the schema location of an unselected alternative. **Defect class:** an equal default's declaration location is chosen by testing only the object schema that immediately holds the property, so the union choices made at ancestor values (which decide the declaring alternative) are never consulted. | fixed | Sweep: read-only grep of Rust sources outside `tests/` (`AppliedDefault` 43, `property_owner` 2, `matched_site` 3, `contested_default_at` 5, `default_files` 74, `schema_default` 39, `InvalidDefault` 10 hits, all read; ~25 default-related hits of `.pointer`/`sites`/`declarations`/`origin:` read) added .29–.31. Repair at the producer: each declaration now carries the union arm of its `default` node; each planner location records the alternative unions it expands; `Fill` keeps the location trail and `matched_site` judges every `(union, member)` of a declaration's arm against the value at the deepest depth expanding that union (else the inserted value), in addition to the old owner check. The first-declaration fallback is kept. Every child is closed below. |
| R6-F1.1 | Shared planner: nested object, discriminator in parent → `/anyOf/1/.../properties/spec/default` | fixed | `required_defaults::matched_arm_pointers::a_nested_object` asserts `/anyOf/N/properties/options/anyOf/1/properties/spec/default` (N = 0/1 for first/second), strict and soft. Restoring the old matching made 9 of the 10 module tests fail. |
| R6-F1.2 | Planner, list traversal: object default inside `options[0]` → second location under `items` | fixed | `matched_arm_pointers::a_list_item`: `/anyOf/N/properties/options/anyOf/1/items/properties/spec/default` |
| R6-F1.3 | Planner, dictionary traversal: object default inside `options.main` → second location under `additionalProperties` | fixed | `matched_arm_pointers::a_dictionary_value`: `/anyOf/N/properties/options/anyOf/1/additionalProperties/properties/spec/default` |
| R6-F1.4 | Planner, tuple traversal: object default in position 0 → second location under `prefixItems/0` | fixed | `matched_arm_pointers::a_tuple_position`: `/anyOf/N/properties/options/anyOf/1/prefixItems/0/properties/spec/default` |
| R6-F1.5 | Pattern-key default: `options.main: null` matching `^main$` → second location under `patternProperties` | fixed | `matched_arm_pointers::a_pattern_key`: `/anyOf/N/properties/options/anyOf/1/patternProperties/^main$/default` |
| R6-F1.6 | Catch-all default: `options.main: null` on dictionary value → second location under `additionalProperties` | fixed | `matched_arm_pointers::a_catch_all_key`: `/anyOf/N/properties/options/anyOf/1/additionalProperties/default`. Also `a_recursive_union_names_each_levels_arm`: one recursive union at two depths terminates and names each level's own arm. |
| R6-F1.7 | Named-type object union: imported tagged type with `options.spec` → `/$defs/Nested-2/...` paired with second file | fixed | `file_value_composition::nested_union_defaults::object::reports_the_selected_alternative`: `second` → `/$defs/Nested-2/properties/options/anyOf/1/properties/spec/default` with `second/types.yaml`; `first` → `/$defs/Nested/...` with `first/types.yaml`. Planner-side `schema_file_arms_name_the_selected_files_declaration` (`file` feature) also checks `contested_default_at`. |
| R6-F1.8 | Named-type list union in `paths[0]` → second definition's location | fixed | `nested_union_defaults::list::reports_the_selected_alternative`. The test locates the pointer in the lowered schema, asserts its only enclosing `kind` is the selected one, and pairs it with the selected file. |
| R6-F1.9 | Named-type dictionary union in `paths.main` → second definition's location | fixed | `nested_union_defaults::dictionary::reports_the_selected_alternative` (same assertions) |
| R6-F1.10 | Root-pattern union in root `main` → second definition's location | fixed | `nested_union_defaults::root_pattern::reports_the_selected_alternative` |
| R6-F1.11 | Tuple-position union at position 0 → second definition's location | fixed | `nested_union_defaults::tuple::reports_the_selected_alternative` |
| R6-F1.12 | Referenced root schema `types/schema.yaml` declaring the imported union → second definition's location | fixed | `nested_union_defaults::referenced_root::reports_the_selected_alternative` |
| R6-F1.13 | Inline root alternatives (the review's prompt) → `/anyOf/1/...` | fixed | `nested_union_defaults::inline_arms::reports_the_selected_alternative`: `/anyOf/1/properties/options/anyOf/1/properties/spec/default`. The pre-fix `md` binary reported `/anyOf/0/...` for this input. |
| R6-F1.14 | Markdown whole-file alternative reader → `/anyOf/1/...` with second file | fixed | `nested_union_defaults::whole_files::reports_the_selected_alternative`: `/anyOf/1/...` paired with `second/nested.yaml` |
| R6-F1.15 | Mixed inline/file-reference reader → `/anyOf/1/...` with second file | fixed | `nested_union_defaults::mixed::reports_the_selected_alternative`: `first` pairs `/anyOf/0/...` with the document; `second` pairs `/anyOf/1/...` with `second/nested.yaml` |
| R6-F1.16 | Standalone whole-file alternative reader → `/anyOf/1/...` with second file | fixed | `nested_union_defaults::union_file::reports_the_selected_alternative` |
| R6-F1.17 | Trigger payload assembly: refusal names the selected definition's pointer and file | fixed | `nested_union_defaults::a_trigger_payload_names_the_selected_alternative`: success record and missing-note refusal give the same selected pointer with `<kind>/types.yaml` |
| R6-F1.18 | Public composition error attribution, selected note missing → selected pointer and file | fixed | Ten `nested_union_defaults::<shape>::refusal_names_the_selected_alternative` tests: refusal pointer equals the validation pointer; the message names it and the selected folder only; `SchemaDefaultOrigin::from` and `schema_default_repair` text asserted |
| R6-F1.19 | CLI successful default record (`md schema validate --output json`, notes present) → second location in `defaults[]` | fixed | `file_value_cli::nested_union_defaults::<shape>` (ten `#[test]`s from one `macro_rules!`): exit 0, exactly one `defaults[]` record with the literal location and file, for both kinds |
| R6-F1.20 | CLI problem attribution, selected note missing → exit 1, second location and file | fixed | Same ten CLI tests: with the selected note removed, exit 1; the problem's `default` record and message carry the same location and file |
| R6-F1.21 | DMLS `data.schema_default` → selected declaration's pointer and file | fixed | DMLS `required_defaults::a_nested_union_file_default_names_the_selected_alternatives_location_and_file`: `/$defs/Nested-2/...` with `second/types.yaml`; first control `/$defs/Nested/...` with `first/types.yaml` |
| R6-F1.22 | Control: direct property beside discriminator keeps each alternative's own pointer | clean | Existing `an_equal_default_on_several_arms_names_the_matched_arms_declaration` passes unchanged |
| R6-F1.23 | Control: first alternative selected keeps first location and file | clean | Every planner shape (.1–.6) and every library/CLI shape (.7–.20) asserts the `first` kind's `/anyOf/0/...` or `/$defs/Nested/...` location with the first file |
| R6-F1.24 | Control: file identity and dependent reads (nested literal/expression/whole-object) still select the second note | clean | Whole `file_value_composition` slice: 173/173 passed, including R5's bound-file and transclusion regressions |
| R6-F1.25 | Control: absent declaring alternative keeps the first declaration's location (accepted fallback) | clean | Existing equal-default test's `third` case still gives `/anyOf/0/properties/spec/default`; `matched_site` still falls back to the first declaration's pointer |
| R6-F1.26 | Claudine acceptance/status/launch decisions unchanged | clean | `composition::schema::defaults_tests` 20/20 and Claudine `file_value_contract` 38/38 passed, including R5's selected/missing-note union-default regressions |
| R6-F1.27 | Claudine launch-control default records report the selected declaration's pointer | fixed | `defaults_tests::a_nested_union_default_record_names_the_selected_alternative`: in `Prompt` and `Container` modes `authored_launch_controls` returns `paths.options.spec` with `/$defs/Nested{,-2}/properties/options/anyOf/1/properties/spec/default` and the matching `<kind>/types.yaml`. Nothing is dropped or refused. |
| R6-F1.28 | Structured error/event and rendered repair projections carry the corrected producer location | clean | Code reading: `SchemaDefaultOrigin::from`, `document_schema.rs:134`, `report_diagnostics.rs:962`, and `schema_default_repair` copy `applied.pointer`/`origin` without reselecting. Asserted through .18's library refusal tests and the CLI `md compose --output json` `detail.schema_default` checks. |
| R6-F1.29 | Sweep: `Fill::check` names `InvalidDefault.pointer` as the first equal declaration even when only another arm's definition refuses the value → name a declaration on the refusing arm | fixed | Reproduced, then fixed: `check` records each refusing arm and names the first declaration on it (fallback: first declaration). `an_equal_default_one_arm_refuses_is_reported_at_that_arms_declaration` (arm 1 `string(max(1); default(abc))`): was `/anyOf/0/...`, now `/anyOf/1/properties/spec/default` |
| R6-F1.30 | Sweep: Darkmatter `literal_declares_default`/`declares_default_at` choose the literal versus root-pattern layer by whether *any* root arm declares the default → reproduce with a selected arm; the selected arm's layer must supply the file | fixed | Reproduced: arm 1 `main: Note@../first/types.yaml`, arm 2 `"<pattern::^main$>": Note@../second/types.yaml`, `kind: second`, `main: null` gave pointer `/anyOf/1/patternProperties/.../default` with file `first/types.yaml`. Fix: `DefaultSites::origin` receives the applied pointer; `top_level_declaration` reads the layer from it (after an optional root `anyOf/N`, `patternProperties` → pattern layer, `properties` → literal layer). The any-arm test remains only as a fallback when the pointer names neither. `nested_union_defaults::a_literal_or_root_pattern_default_follows_the_selected_alternative` failed before and passes after, in both arm orders. The repo skill `darkmatter/schema.md` was updated. |
| R6-F1.31 | Sweep: pairing consumers `EffectiveSchema::complete` (origin beside producer pointer), `attribute_problems` message, and `schema_validation_remedy` dedupe by `(pointer, origin, path)` → consistent pair once the producer is corrected | clean | `complete` now derives both halves from one applied default (see .30); `attribute_problems`' message is asserted by the .18/.20 tests; the remedy's dedupe key is now consistent. No change needed. |

> **inventory complete:** 32 rows

### Outcome

**complete**: 10:56:49 to 14:46 (about 3 h 50 min, about 2 h 40 min of it cross-OS runs).

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. All 31 child rows are closed: 19 fixed and 12 clean. Two of the fixed rows were found by the sweep (.29 and .30) and were real defects. No row is open.

A late find outside the ledger class: `darkmatter/lib/tests/l1/file_value_transclusion.rs` imported `TransclusionError` at module level but used it only in a `#[cfg(unix)]` test. That was an unused-import warning on native Windows, so the import moved into that test.

Final verification on Linux, after the last change:

| Command | Result |
| --- | --- |
| `simplified-schema`: `just test` | 2868 + 2379 (no default features) passed; none slow |
| `darkmatter`: `just test` | 21763 passed, 10 skipped; 31 slow (all `darkmatter-lsp::l1` editor tests) |
| `claudine`: `just test` | 18256 passed, 16 skipped; 1022 slow |
| `just lint` in simplified-schema, darkmatter (rerun after the test-file edit), and claudine | passed |
| `just test-slice 'test(/^file_value_transclusion::/)'` (darkmatter, after the import move) | 56 passed |

Cross-OS check (required: more than three affected packages, and the tests compare diagnostics that contain paths). Each OS ran all six packages, `simplified-schema`, `darkmatter`, `darkmatter-cli`, `darkmatter-lsp`, `claudine` and `claudine-cli`, through `just cross-check <package> --os <os>`:

| OS | Result |
| --- | --- |
| macOS (`bolt`) | All passed: 2868, 15513, 3489, 2742, 8395, 9539. |
| Windows (`build-win`) | All passed: 2867, 15422, 3462, 2735, 8296, 8097 (3143 slow). Round 1 of `darkmatter` failed to compile: `generic_array` "required to be available in rlib format" (rig artifact state). It also showed the Windows unused-import warning above. Round 2, after the import fix, passed in full. |
| WSL2 (`build-wsl`) | All passed: 2868, 15512, 3487, 2741, 8395, 9540. Round 1: `claudine`/`claudine-cli` never reached tests because the rig's disk was full ("No space left on device"; its scheduled sweep cannot start because its runner path is missing); `just sweep build-wsl` freed 28 GB. Round 1 also had 18 `darkmatter-lsp` failures (17 slow editor tests timing out at about 15 s, and `router::logging_tests::a_slow_hover_logs_one_warn_slow_request`) during a 296 s run. Round 2 of the whole package passed in 113 s, so these were load-induced. |

Slow tests (two-attempt rule; none was introduced by this repair, and no new test exceeds 1 s):

- `claudine-cli::l1 file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`, Linux: 15.24 s in the package run and 13.5 s alone. `file_value_an_inline_lists_call_supplies_its_body_steps_input`, Linux: 11.51 s in the package run and 10.7 s alone. Both attempts were already spent in review-1's repair (plan synchronization and scratch memory: no gain; cheaper fixtures: about 8.9 s). Reported, not chased.
- `darkmatter-lsp::l1` editor family, Linux: 31 tests at 5.0–7.4 s in the package run. Alone: `registered_error_codes::container_events::reads::task_file` 5.94 s and `claudine_task_guards::a_misplaced_group_when_stays_unknown` 5.28 s. The slow-test history records 5.1–7.4 s and 6.0–7.1 s for them before this repair, so the planner change did not slow them. These belong to the population earlier reviews reported; no new attempt was made.
- `claudine-cli::l1`, Linux: 1022 slow in a run under host load averaging about 17–20 from other work; earlier records show 960–976. Spot check: `dry_run_body_mode::empty_leg_name_cannot_register` took 5.95 s alone, against 6.1–7.1 s before this repair. These are pre-existing and reported.
- Native Windows `claudine-cli`: 3143 slow, consistent with the earlier native-Windows reports.
