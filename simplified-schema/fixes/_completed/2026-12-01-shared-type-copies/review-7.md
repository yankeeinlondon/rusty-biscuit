---
$schema: "feature-review.yaml"
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.1-sol"
recurrence: false
created: "2026-12-02T08:27:04+00:00"
spec: "2026-12-01-shared-type-copies/spec.md"
implemented: false
description: "A **fix** review of `2026-12-01-shared-type-copies/spec.md`"
fix: "2026-12-01-shared-type-copies/review-7.md"
previous: "2026-12-01-shared-type-copies/review-6.md"
---

# Review 7 — Shared type copies

The fix is production ready. Both findings carried by review 6 are verified fixed, including every child in its repair ledger. No new finding or unresolved author decision remains.

## Previous Finding Verification

The repair claims in [review 6](./review-6.md#repair) were checked against the current files and public-API tests. The remaining part of R5-F1 was documentation; its earlier runtime repairs were also checked for regression.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R5-F1 — Named-type guide incorrectly says an unconstrained use of a constrained alias is copied | R5-F1.9a, R5-F1.9b, R5-F1.9c; preserve the earlier behavioral repair | verified fixed | Every documentation instance is checked below. All 14 `shared_merged_constraints` tests passed through the public Simplified Schema facade; the Darkmatter phase and headless editor cases also passed. | None. |
| R5-F1.9a — Alias table row | Explain that plain `narrow@./types.yaml` references the stored merged body | verified fixed | The [guide](simplified-schema/docs/topics/language/objects-and-named-types.md#when-one-use-is-copied-instead) now says exactly that. `shared_merged_constraints::an_alias_keeps_one_effective_bound_wherever_the_postfix_is` asserts a reference for the plain `Narrow(required)` use, `maxProperties: 2` in its stored body, and a copy for `Alias(required; max-keys(2))`. The test passed. | None. |
| R5-F1.9b — Alias explanation | Distinguish a constrained occurrence inside an alias declaration from a later plain use of that alias | verified fixed | The adjacent bullet distinguishes `narrow(max-keys(1))`, which copies the alias chain, from `narrow: settings(max-keys(2))`, which merges into the stored alias body. This agrees with `use_is_representable`, alias expansion, and the passing public-API test. | None. |
| R5-F1.9c — Alias wording sweep | Union guide, README, Simplified Schema skill, Darkmatter schema skill and docs, and editor docs | verified fixed | Searched the named sites for alias-copy claims and read the relevant storage and eligibility passages. None says that an internal copy makes every later use a copy. The union guide's `narrows(...)` examples concern expression guards. | None. |
| R6-F1 — Public Rust documentation still states the obsolete repeated-use storage rule | R6-F1.1, R6-F1.2, R6-F1.3 | verified fixed | Both named comments now describe value-reachable structured types without an ordinary-use count. The distinct editor compatibility rule remains explicit. | None. |
| R6-F1.1 — Definition-table module documentation | Ordinary selection, per-use eligibility, unneeded bodies, compatibility projection, and explicit inlining | verified fixed | The [definition-table documentation](simplified-schema/lib/src/simplified/definitions.rs) now explains these separately. `shared_selection_projection` passed all six controls, including single-use storage, repeated authored uses, callable-only reach, distinct source identities, and `Sharing::Off`. | None. |
| R6-F1.2 — Sharing enum documentation | Remove the repeated-use condition from the ordinary storage choice | verified fixed | The [resolver documentation](simplified-schema/lib/src/resolve.rs) now describes storing the acyclic structured definitions a value reaches or inlining them. The variant documentation retains the distinction between automatic selection and explicit acyclic inlining. | None. |
| R6-F1.3 — Storage-count wording sweep | Simplified Schema source, docs, README and skill; Darkmatter source, schema/editor docs and skill | verified fixed | Searched for repeated-use, single-use, and two-site descriptions and checked their context. Remaining two-site statements describe the compatibility projection or hover. Graph selection has no ordinary-use count; definition publication follows surviving references. The single-use public-API controls passed. | None. |

Earlier reviews have no still-open finding or pending human ruling. Their repaired classes remain closed; the relevant tests ran again in this review:

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Standalone union validators lose schema targets named by anchors or resource IDs | R1-F1.1–R1-F1.10 | verified fixed | `arm_reference_scope` and scope tests passed. Read the fallback that retains broader reference scope for anchors, resource IDs, dynamic references, and draft-7 definitions. | None. |
| R1-F2 — Some editor routes expose the new stored-type representation in hover | R1-F2.1–R1-F2.9 | verified fixed | Headless recursive-schema, whole-YAML, configuration, template, host-registration, and lifecycle editor cases passed. Both stored-body traversal and compatible hover are asserted. | None. |
| R1-F3 — Editor validation and hover can read different versions of one schema | R1-F3.1–R1-F3.9 | verified fixed | Generation-read, watched-file, explicit-contract, host-publication, workspace-kind, and template tests passed. | None. |
| R1-F4 — Claudine's schema matrix exceeds the Level 1 time budget | R1-F4.1–R1-F4.20 | verified fixed | Installed and embedded matrix cases passed. The four full-bundle controls took 1.332–1.400 seconds; the split doctor checks took 3.258 and 3.226 seconds. | None. |
| R1-F5 — Changes to catalog type comparison skip downstream artifact freshness tests | R1-F5.1–R1-F5.5 | verified fixed | Both downstream manifests and freshness tests still declare `resolve/recursive/substitute.rs`, `resolve/presentation.rs`, and `resolve/recursive.rs`; the freshness checks run in the owner suites. No planner or input declaration changed in this repair. | None. |
| R2-F1 — A template that returns an import loses the compatible hover | R2-F1.1–R2-F1.8 | verified fixed | Returned-import editor and bundle-boundary cases passed. Replay uses recorded slot values, admitted source texts, and selected files. | None. |
| R2-F2 — Stored named types change collection and expression diagnostics | R2-F2.1–R2-F2.17 | verified fixed | Collection guards, sorting, callback members, passive-call checks, composition, and CLI cases passed. The previously accepted stored-type message choice stays accepted. | None. |
| R3-F1 — Editor preparation can select a different schema file for the same generation | R3-F1.1–R3-F1.13 | verified fixed | `template_replay`, `generation_reads`, file-selection, and authored-error-order cases passed, including a closer match, removal, and replacement by a directory. | None. |
| R3-F2 — Stored types change expression completion labels and details | R3-F2.1–R3-F2.13 | verified fixed | Collection, host-global, `current`, option-argument, expression-guard, and shared-consumer cases passed. | None. |
| R4-F1 — Editor authoring features can use a different schema file from validation | R4-F1.1–R4-F1.11 | verified fixed | Generation-read and replay tests passed for reference previews, navigation, named-type catalogs, suggestion lint, standalone authoring, and later invalidation. Both cold and already-retained selections are recorded. | None. |
| R4-F2 — Storing nested types can reorder expression completions | R4-F2.1–R4-F2.10 | verified fixed | `collection_editor::stored_nested_types_keep_the_inline_member_order_of_two_alternatives` passed its stored, mixed, and inline forms, checking completion labels, details, order, `sortText`, and six hovers. | None. |

The original runtime instances of R5-F1 also remain repaired: direct and alias bounds, repeated exclusions, list bounds and uniqueness, conversion, root-union selection, nested alternatives, defaults, ordinary-reference controls, and contradictory bounds all passed. Darkmatter's unphased, launch, completion, Markdown-editor, and whole-YAML-editor routes passed their corresponding checks. No partial repair or newly found sibling remains.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No finding recurs in this review. Earlier repaired runtime defects did not reproduce, and review 6's documentation repairs are complete.

## Spec Coverage and Verification

Every user-facing requirement here is appropriately checked at Level 1. Schema preparation and validation are library results; editor completion, hover, diagnostics, and ranges are returned language-server responses exercised by headless requests. This fix adds no terminal rendering or keyboard behavior that requires Level 2 or Level 3 evidence.

| Spec requirement | Verification and level |
| --- | --- |
| Store reachable structured types, including one use; preserve identities, recursion, and import depth | Level 1 resolver and shared-selection suites passed. Read graph selection, alias structure discovery, per-use eligibility, and publication of only reference-reachable definitions. Callable-only and unused declarations remain excluded; explicit inlining and the editor projection retain their distinct rules. |
| Preserve union flattening and composition winners | Level 1 object-composition and shared-selection cases passed. The shipped pool assertions check typed and JSON references for the composition trigger, both inline-composition arms, and all three lifecycle bundle variants in ordered flattened unions. |
| Preserve required/optional/null behavior, annotations, conversion, alternative selection, and phases | Level 1 required-default, shared-consumer, merged-constraint, raw-shape conversion, and Claudine route cases exercise these boundaries. The phase cases cover both launch and completion, alongside unphased validation. |
| Preserve default origins, authored locations, and every affected instance path | Level 1 default and diagnostic cases passed. `composition_defaults::eager_file_defaults::two_holders_of_one_imported_type_are_each_repaired` and the repair-guidance unit case retain both document paths when the generated default pointer is shared. Generated pointers are checked by the keyword they identify. |
| Preserve layering and the accepted `$id` refusal | Level 1 merge and shared-consumer cases passed, including same-name types from separate files, whole-property replacement with isolation, and `a_baseline_storing_a_single_use_type_cannot_move_it_into_an_arm_with_its_own_id`. Its unscoped and inline controls also pass. The author's decision to retain this refusal is unchanged. |
| Preserve completion labels, details, order, hover, diagnostic ranges, and source observations | Level 1 headless editor suites passed, including the pinned Claudine loop/stack/bundle response fixture, counters proving stored definitions were opened, single-use hover, generation reads, template replay, and nested completion ordering. |
| Preserve shipped corpus meaning and declaration origins | Reran the captured corpus comparison over all 48 records using `target/shared-type-copies-baseline/tools/compare2.py`: zero differing records and zero origin problems. The comparison opens acyclic stored definitions, leaves recursive references intact, and compares ordered alternatives and use-site annotations. |
| Revisions, artifact loading/source parity, digests, pooling, and size cap | Owner freshness and round-trip tests compare source generation with checked-in artifacts. Current revisions and sizes are recorded below; existing wire version 2 is retained. |
| Update current documentation and skills | Read the named-type and union guides, layering restriction/workarounds, artifact measurements, README link, graph and definition-table comments, and relevant skills. Ordinary storage and editor compatibility are now described separately. |

The changes select and consume already-parsed type definitions; they do not add or change a configuration-field validator or file-format loader. A new input-robustness matrix is therefore not applicable. Existing loader and artifact admission tests remain selected by Level 1.

### Artifact measurements

Measured the checked-in bytes and compact inline-baseline value directly:

| Owner or section | Before | Current | Preparation revision |
| --- | ---: | ---: | --- |
| Simplified Schema | 7,003 bytes | 7,003 bytes | 6, unchanged |
| Darkmatter | 1,212,723 bytes | 1,221,372 bytes | 6 → 7 |
| Claudine | 2,418,904 bytes | 1,132,181 bytes | 8 → 9 |
| Darkmatter `inline_baseline` | 439,721 bytes | 439,721 bytes | Part of Darkmatter |

Claudine is below the required 1,300,000-byte limit. Its typed and JSON pools each contain 104 entries. The unchanged Simplified Schema envelope payload needs no revision bump; the changed owners have their preparation revisions advanced.

### Commands and timing

Canonical Linux verification:

- `just test` in `simplified-schema/`: 2,800 passed with the usual features and 2,323 without default features; none reached five seconds.
- `just lint` in `simplified-schema/`: passed all three feature configurations.
- `just test` in `darkmatter/`: nextest reported 19,173 tests passed, 10 skipped. Three tests exceeded five seconds under load and were checked individually as shown below.
- `just test` in `claudine/`: 16,179 passed, 16 skipped; none reached five seconds. Nextest completed in 550.884 seconds. All three owner freshness checks, Claudine's source/artifact round trip, pooled-reference assertions, size cap, and shipped validation routes passed in the owner runs.
- `just check-tier-coverage simplified-schema darkmatter claudine`: zero stranded tests. The new Simplified Schema test module is declared by `tests/l1/main.rs`, its `l1` target is declared in `Cargo.toml`, and the required `file` feature is enabled by default in CI.

The Darkmatter run took 99.992 seconds in nextest. At its completion, `uptime` reported load averages of 31.62, 17.13, and 15.24 on the 16-core host, whose core count was checked with `sniff cpu --json`. All three flagged tests were below ten seconds and passed a separate, exact-name `just test-slice` run below five seconds, satisfying the repository's loaded-host timing rule:

| Darkmatter editor test in `registered_error_codes` | Full run | Alone |
| --- | ---: | ---: |
| `a_then_body_operand_span_is_narrowed_by_its_guard` | 5.043 s | 2.159 s |
| `the_cause_code_and_detail_are_checked_like_the_errors_own` | 5.063 s | 1.708 s |
| `the_shared_list_codes_are_known_beside_the_hosts_own` | 5.396 s | 1.771 s |

These are cleared timing observations, not unresolved slow-test findings. Cross-OS execution remains CI's responsibility, as this review's readiness rules specify.

## Implementation Record Correction

Corrected one stale statement in [implementation-log.md](./implementation-log.md) and added a dated iteration-7 note. Its Phase 3 entry called Simplified Schema's [presentation-mode query](simplified-schema/lib/src/resolve/presentation.rs) `pub(crate)`; the current declaration is public, with documentation explaining how hosts can distinguish preparation modes in their own caches. This was verified against its declaration and the passing mode-separation, nesting, and unwind tests. It is a record correction, not a finding or an author decision.

Review 6's `next` link now points to this review; its implementation claims remain unchanged. This review changes no production code, test, artifact, or spec.

The final review frontmatter passed `md schema validate` against `feature-review.yaml`, and `git diff --check` passed.
