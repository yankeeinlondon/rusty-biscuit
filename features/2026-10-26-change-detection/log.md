---
implementation_1: "2026-11-27T20:48:50-08:00"
implementation_2: "2026-11-27T22:32:29-08:00"
---

# Change Detection: Review Implementation Log

## Implementation of Review Findings #1

> **started at:** 2026-11-27T20:48:50-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the earlier implementation record lives in `implementation-log.md`; this file records only the review/fix cycle

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Incomplete Rust spans hide declaration and implementation changes | fixed | every child below verified; full spans from Tree Hugger `declaration_spans`, byte-level unassigned text |
| R1-F1.1 | Top-level constant initializer/type/visibility edits → modified constant with facets and retained evidence | fixed | `declaration_spans::declaration_constant_initializer_type_and_visibility_edits_modify_it` |
| R1-F1.2 | Inherent associated constant initializer edit → modification or explicit observation | fixed | `declaration_spans::declaration_associated_constants_are_compared_whole` (`S::F` modified) |
| R1-F1.3 | Trait associated constant default edit → constant change retained, trait uncertainty kept | fixed | same test: `T::D` and `T` modified, `trait_dispatch` limit kept |
| R1-F1.4 | Single-line macro_rules expansion edit → modified macro and macro uncertainty | fixed | `declaration_spans::declaration_macro_rules_edits_modify_the_macro_with_its_uncertainty` (one-line case, `macro_expansion` limit) |
| R1-F1.5 | Multiline macro_rules edit → macro change and its uncertainty retained | fixed | same test (multiline case) |
| R1-F1.6 | Named struct field type/visibility/multiline edits → field modified with facets | fixed | `declaration_spans::declaration_struct_and_union_field_edits_modify_the_field` (type, visibility, multiline) |
| R1-F1.7 | Named union field type edit → field modified | fixed | same test (union field) |
| R1-F1.8 | Enum variant discriminant/payload edits → variant modified | fixed | `declaration_spans::declaration_enum_variant_discriminant_and_payload_edits_modify_the_variant` |
| R1-F1.9 | impl A for S → impl B for S header change → preserved with uncertainty | fixed | `declaration_spans::declaration_impl_header_edit_beside_a_method_stays_on_the_file` (unassigned range at line 4 both sides, located `trait_dispatch`) |
| R1-F1.10 | Attribute separated from fn by ordinary comment → attribute change belongs to fn | fixed | `declaration_spans::declaration_attribute_attaches_across_an_ordinary_comment` |
| R1-F1.11 | Functions, methods, associated types, statics, type aliases (clean controls) → preserved | clean | `declaration_spans::declaration_controls_with_full_spans_stay_modified` |
| R1-F1.12 | Struct/union/enum/trait/module parents and tuple structs (clean controls) → preserved | clean | `declaration_spans::declaration_parent_bodies_keep_their_changes_and_children` |
| R1-F1.13 | Changed pub use with no declaration (clean control) → unassigned lines preserved | clean | `declaration_spans::declaration_changed_use_without_a_declaration_stays_on_the_file` |
| R1-F1.14 | Downstream changed-item classification, effects, side_limits → incomplete span never establishes unchanged | fixed | `declaration_spans::declaration_changed_constant_reaches_its_readers_and_limits` (`file_local` F→read, `cross_file_reference`) |
| R1-F1.15 | Inherent `impl` header edit sharing a line with a method (discovered) → retained as unassigned | fixed | unit `source_unassigned_text_is_located_by_byte_not_by_line` |
| R1-F2 | Attribute normalization erases meaningful literal changes | fixed | every child below verified; literal-aware normalization plus raw-text fallback |
| R1-F2.1 | #[doc] paragraph break → space on a fn → modified with attribute/documentation flag | fixed | `declaration_text::declaration_text_doc_attribute_paragraph_break_is_an_attribute_change` |
| R1-F2.2 | Same edit on #[test] fn → modified declaration and test candidate | fixed | `declaration_text::declaration_text_doc_attribute_edit_on_a_test_is_a_test_change` |
| R1-F2.3 | Downstream changed set, ranges, effects for that edit → change not erased | fixed | F2.1 test asserts ranges both sides, `file_local` f→g, `cross_file_reference` limit |
| R1-F2.4 | #[allow(dead_code)] → #[allow(unused)] (clean control) | clean | `declaration_text::declaration_text_attribute_doc_and_body_edits_keep_their_flags` |
| R1-F2.5 | /// paragraph edit (clean control) | clean | same test (`documentation` only) |
| R1-F2.6 | Body string whitespace (clean control) | clean | same test (`body` only) |
| R1-F2.7 | Static string initializer whitespace / fn type edit header comparison (clean control) | fixed | `declaration_text::declaration_text_header_facet_edits_keep_their_flags`: string initializer whitespace now sets `signature` (previously only the raw-header fallback caught it) |
| R1-F2.8 | Visibility private → public (clean control) | clean | same test (`visibility`, `possible_interface_change`) |
| R1-F2.9 | Whitespace inside a top-level macro invocation string (discovered) → unassigned range | fixed | `declaration_text::declaration_text_whitespace_inside_a_top_level_macro_invocation_stays_on_the_file` |
| R1-F2.10 | Whitespace inside a comment between attributes and item (discovered) → modified | fixed | `declaration_text::declaration_text_whitespace_no_facet_owns_still_modifies_it` |
| R1-F2.11 | Whitespace inside raw-string or char literals (discovered) → facet set | fixed | `declaration_text::declaration_text_raw_string_and_char_literals_keep_their_whitespace` |
| R1-F2.12 | Literal scanner must not treat a lifetime or `b'"'` as a string start (discovered) | clean | `declaration_text::declaration_text_whitespace_no_facet_owns_still_modifies_it` |
| R1-F2.13 | R1-F1 residual: whitespace inside a `macro_rules!` string → modified macro | fixed | `declaration_text::declaration_text_whitespace_inside_a_macro_string_modifies_the_macro` |
| R1-F3 | Rust module discovery bypasses the shared parse cache | fixed | every child below verified; one `RustCache` shared by module discovery and comparison |
| R1-F3.1 | Old-side module walk for changed library root → one shared parse per distinct text | fixed | `parse_sharing::parse_body_edit_on_a_lib_only_package_parses_each_text_once` (parse log exactly [old, new]) |
| R1-F3.2 | New-side walk of other root text → reuse facts in declaration comparison | fixed | same test |
| R1-F3.3 | Identical module contents across sides / shared by targets → reuse content facts | fixed | `parse_sharing::parse_module_shared_by_lib_and_test_targets_is_extracted_once_per_content`; target/module context kept separate |
| R1-F3.4 | Declaration comparison shares the same cache as module discovery | fixed | both tests above; `CargoSide::rust_context` takes `&RustCache` |
| R1-F3.5 | Public-pipeline extraction-count test replaces test-only method coverage | fixed | test-only test removed; new tests run the public pipeline and assert independently stated facts |
| R1-F3.6 | Config/Cargo ParseCache and documentation digest cache (clean controls) | clean | `parse_sharing::parse_manifest_and_document_readers_share_one_parse_across_sides` (parse log proves one config parse per manifest text, one README parse) |
| R1-F3.7 | Module shared by two targets re-extracted per walk (discovered: 10 extractions where 4 needed) | fixed | `parse_sharing::parse_module_shared_by_lib_and_test_targets_is_extracted_once_per_content` |
| R1-F4 | Cargo validation failures become authoritative empty or missing facts | fixed | every child below verified; `FeatureSelection`, per-side lock unreadable state |
| R1-F4.1 | Normal/dev/build/target dependency features = 123 → unknown feature state preserved | fixed | `robustness::features_{normal,dev,build,target}_{control,integer}` |
| R1-F4.2 | Workspace dependency definition invalid features → unknown state | fixed | `robustness::features_workspace_definition_{control,integer}` |
| R1-F4.3 | Inherited dependency invalid member/workspace features → uncertainty propagated through union | fixed | `robustness::features_inherited_member_{control,integer,mixed}`, `features_inherited_subset_is_not_the_effective_list` |
| R1-F4.4 | Feature validator: absent, [], wrong scalar/table, mixed, all-invalid → only valid defaults known | fixed | `robustness::features_walk_{absent,empty,duplicates,string,boolean,table,mixed,empty_element,all_invalid}` |
| R1-F4.5 | changed_fields / compare_manifests compare validity as well as values | fixed | feature cells assert `changed_fields ∋ features`; `features_unestablished_to_known_is_a_change` |
| R1-F4.6 | Lock package list wrong whole field / absent without legacy root (clean control) | clean | `robustness::lock_decision_list_whole_field`, existing `cargo_exception_lockfile_forms` |
| R1-F4.7 | Lock wrong element / all-invalid list → no false removal, limit present | fixed | `robustness::lock_decision_list_wrong_element`, `lock_decision_list_all_invalid` |
| R1-F4.8 | Lock mixed valid/invalid elements → valid rows kept, missing not proven absent | fixed | `robustness::lock_decision_list_mixed` |
| R1-F4.9 | Lock record name absent/empty/wrong type → uncertainty, no removal | fixed | `robustness::lock_decision_name_{absent,empty,wrong_type}` |
| R1-F4.10 | Lock record version absent/empty/wrong type → uncertainty | fixed | `robustness::lock_decision_version_{absent,empty,wrong_type}` |
| R1-F4.11 | Lock record source empty/wrong type → uncertainty; absent source stays local | fixed | `robustness::lock_decision_source_{empty,wrong_type}`; `lock_decision_source_absent` keeps local meaning |
| R1-F4.12 | Lock pairing / added / removed / old malformed side → each inference guarded | fixed | `robustness::lock_decision_pairing_withheld_for_unreadable_name`, `lock_decision_old_side_{version_unreadable,name_unreadable,keeps_other_names}`, `lock_unreadable_record_withholds_only_its_name` |
| R1-F4.13 | Workspace members/exclude (clean control) | clean | existing `cargo_exception_malformed_entries_keep_independent_siblings`, `list_walk_*` |
| R1-F4.14 | Target required-features and source-inputs (clean control) | clean | `robustness::cargo_rejected_booleans_and_source_inputs_keep_their_state`, existing `list_required_features` |
| R1-F4.15 | Target table arrays and optional/default-features booleans (clean control) | clean | same test (`Unestablished` booleans in `changed_fields`); target lists by `list_invalid` invariant |
| R1-F4.16 | Rejected `version`, `package`, git `branch`/`tag`/`rev` compared equal to absent (discovered) | fixed | `robustness::cargo_rejected_scalar_fields_differ_from_absent_ones` |
| R1-F5 | Published caller-skill links do not resolve after installation | fixed | every child below verified; shared publish step `scripts/skill_links.py` |
| R1-F5.1 | SKILL.md links to cli.md, overview.md, report.md resolve after installation | fixed | installed SKILL.md 3 broken → 0 |
| R1-F5.2 | Installed cli.md local targets resolve (5 broken) | fixed | installed cli.md 5 broken → 0 |
| R1-F5.3 | Installed overview.md local targets resolve (7 broken) | fixed | installed overview.md 7 broken → 0 (Tree Hugger README → GitHub `main` URL) |
| R1-F5.4 | Installed report.md local targets resolve, including the JSON schema (3 broken) | fixed | installed report.md 3 broken → 0; schema bundled from docs on each publish |
| R1-F5.5 | `use-darkmatter` caller skill: same composed-link defect (discovered) | fixed | 7/7 broken → 0/7; republished and checked from `/tmp` |
| R1-F5.6 | `use-dmls` caller skill: same defect (discovered) | fixed | 10/10 → 0/10; republished and checked |
| R1-F5.7 | `use-claudine` caller skill: same defect (discovered) | fixed | 13/13 → 0/13; republished and checked |

### Progress

- starting the work on 'R1-F1 Incomplete Rust spans' at 20:49:41
        - host load average ~48 on 10 cores at start (other processes); subagent verification kept to focused nextest filters
        - defect class: the Rust source analysis took a declaration's name as its whole extent and treated any covered part of a changed line as covering the whole line
        - Tree Hugger's captured analysis gains `declaration_spans`, `comment_spans` and `impl_blocks` (`RustImplBlock`); extractor records unchanged, so no `EXTRACTOR_REVISION` bump
        - change detection compares whole declaration items, attaches attributes/docs across ordinary comments, and locates unassigned changed text by byte (word diff inside replaced blocks ≤ 16 KiB, prefix/suffix trim above)
        - a changed trait `impl` header adds a located `trait_dispatch` limit; an inherent header edit stays an unassigned range
        - discovered R1-F1.15: an inherent `impl` header edit sharing a line with a method was hidden too; fixed and tested
        - decision: body-less items (const, macro, field, variant) report initializer/payload edits as `signature`, matching statics; a separate value facet would need a schema change
        - mutation check: restoring the name-only span made 6 of the 11 new tests fail
        - scoped checks: tree-hugger `captured_rust` 7/7; change-detection source/analysis filter 59/59, analyze/layout/capture/robust filter 226/226; CLI 1/1; `just lint` passes in both areas
- work completed for 'R1-F1 Incomplete Rust spans' at 21:24:32
- starting the work on 'R1-F2 Attribute normalization' at 21:24:32
        - defect class: whitespace was collapsed inside source literals, and equality of every normalized facet overrode an actual declaration-text difference
        - attribute/header normalization is now literal-aware (string, byte/C string, raw string, char literals; lifetimes left alone)
        - raw-text fallback: a paired declaration whose text differs is always `modified`; when no facet owns the difference `other_text_changed` is set (no schema change)
        - decision: insignificant whitespace (rewrapped attribute arguments, comment whitespace) still marks the declaration `modified` via `other_text_changed`; ignoring it would reopen this class
        - discovered and fixed R1-F2.9 (whitespace inside a top-level macro invocation string), R1-F2.10 (comment-gap whitespace), R1-F2.11 (raw/char literals), R1-F2.12 (lifetime and `b'"'` scanning) plus the R1-F1 residual (whitespace inside a `macro_rules!` string)
        - the subagent observed `compare.rs` changing on disk mid-run; its edits were intact — reconciled during final inspection
        - scoped checks: declaration/source filter 95/95, analysis/analyze/robustness filter 183/183; `just lint` clean
- work completed for 'R1-F2 Attribute normalization' at 21:38:00
- starting the work on 'R1-F3 Parse cache bypass' at 21:38:00
        - defect class: one production reader of some content called the parser directly while another reader of the same content used the report's cache, and the sharing test called a test-only method
        - `CargoSide::rust_context` now takes the report's `&RustCache`; the free `source::module_declarations` and the test-only counter are removed; `RustCache::module_declarations` is production code
        - new `testing::analyze_recording_parses` (behind `test-fixtures`) logs every Rust, config and documentation parse at the extractor itself; `tests/l1/parse_sharing.rs` adds 3 public-pipeline tests
        - discovered R1-F3.7: with a module shared by lib + test targets, the old code did 10 extractions where 4 are needed (measured by a temporary revert); fixed
        - R1-F3.6 confirmed by the parse log, not only by reading code
        - mutation check: bypassing the cache made 2 of the 3 new tests fail (the config/doc control passed as expected)
        - scoped checks: source/cargo/cache filter 92/92; `cargo nextest run -p change-detection` 366/366; `just lint` clean
- work completed for 'R1-F3 Parse cache bypass' at 21:48:29
- starting the work on 'R1-F4 Cargo validation state' at 21:48:29
        - defect class: each Cargo validator kept its located diagnostic but dropped its absent/valid/invalid state before the two sides were compared or a row was declared missing
        - new `FeatureSelection` (`Known(list)` or `Unestablished`), serialized as an array or `"unestablished"`; schema `features` is now a `oneOf`; a mixed valid/invalid list is wholly `unestablished`
        - decision: value-or-`"unestablished"` chosen to match the existing tri-state booleans; rejected alternatives were omitting the key (readers would default to `[]`), `null`, and a separate completeness flag (ignorable)
        - inherited feature union, whole-invalid declarations, invalid `workspace` flag and unresolved inheritance now yield `unestablished`; `changed_fields` compares validity
        - lockfile: per-side `Unreadable { any, names }` carried out of `read_rows`; additions need the old side to rule the name out, removals the new side, pairings both; each unreadable record gets a located `lock_resolution_unestablished` limit
        - discovered and fixed R1-F4.16: rejected `version`, `package` and git `branch`/`tag`/`rev` compared equal to absent
        - scoped checks: cargo/lock/feature filter 239 passed; `cargo nextest run -p change-detection -p change-detection-cli` 438 passed; `just lint` clean
- work completed for 'R1-F4 Cargo validation state' at 22:07:03
- starting the work on 'R1-F5 Caller-skill links' at 22:07:03
        - defect class: composition spells every resolved local link from the repository root, so a skill installed outside the repository links to nothing
        - Darkmatter has no option to write links relative to an output location; rather than add a Darkmatter feature, a shared post-composition step (`scripts/skill_links.py`, called from `_publish_use_skills`) repoints bundled links, copies non-Markdown files beside mirrored pages (bundles `change-report-v1.schema.json` without a second checked-in copy), sends other repository files to GitHub `main`, and fails publication on any unresolved local link
        - installed `use-change-detection`: 18/18 local links broken → 0/17 (verified by a link-resolution script run from `/tmp`); a synthetic broken link makes publication exit 1
        - discovered R1-F5.5–R1-F5.7: `use-darkmatter` (7/7), `use-dmls` (10/10) and `use-claudine` (13/13) had the same defect; all 0 broken after the shared step (temporary-destination publishes)
        - CLAUDE.md "Skill Audiences" gains one bullet describing link handling during publication
- work completed for 'R1-F5 Caller-skill links' at 22:14:34
- starting final reconciliation and gates at 22:14:34
        - inspected the combined diff: R1-F1/R1-F2 edits to `source/compare.rs` coexist (the full suite exercising both test files passes); the on-disk change R1-F2's subagent noticed was R1-F1's final state, not a conflicting writer
        - decision: `ANALYZER_VERSION` and `SCHEMA_VERSION` stay at `1`; the package is unreleased with no consumer or cache of v1 reports, matching the review's accepted "do not advance between unreleased phases" decision; reversible, so ledger only (no human review item)
        - republished `use-darkmatter`, `use-dmls` and `use-claudine` so the installed copies carry the R1-F5 link fix
        - cross-OS checks were not rerun locally. The repairs include in-memory text/TOML comparison and new filesystem-path resolution in the publish-time Python script; hosted cross-OS proof remains CI's responsibility.
- final gates completed at 22:24:30

### Completion Report

- **outcome: complete** — elapsed about 1 h 36 min (20:48:50 → 22:24:30)
- parent findings: **5 total = 5 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed**
- child rows: 58 instance/consumer rows (47 from the review plus 11 discovered: R1-F1.15, R1-F2.9–R1-F2.13, R1-F3.7, R1-F4.16, R1-F5.5–R1-F5.7); 43 fixed, 15 clean, none open
- verified repairs:
        - R1-F1: whole Rust declaration spans (const, macro, field, variant, associated items, impl blocks) from Tree Hugger's captured analysis; attributes/docs attach across ordinary comments; unassigned text located by byte; changed trait-impl headers add `trait_dispatch`
        - R1-F2: literal-aware attribute/header normalization; a paired declaration whose text differs is always `modified` (`other_text_changed` when no facet owns the edit)
        - R1-F3: Cargo module discovery and declaration comparison share the report's `RustCache`; a parse log behind `test-fixtures` proves one parse per distinct content through the public pipeline
        - R1-F4: `features` is a known list or `"unestablished"` (schema and docs updated); validity is compared; lockfile additions/removals/pairings require the relevant side to rule a name out, with located `lock_resolution_unestablished` limits
        - R1-F5: shared publish step makes every installed caller skill's local links resolve and fails publication otherwise
- open findings: none
- changed files (this cycle):
        - Tree Hugger: `tree-hugger/lib/src/file/captured.rs`, `tree-hugger/lib/src/lib.rs`, `tree-hugger/lib/tests/l1/captured_rust.rs`, `tree-hugger/docs/library.md`, `.claude/skills/tree-hugger/api-reference.md` (R1-F1)
        - change detection source: `change-detection/lib/src/source.rs`, `source/facts.rs`, `source/compare.rs`, `source/tests.rs` (R1-F1, R1-F2, R1-F3)
        - change detection Cargo/report: `change-detection/lib/src/cargo.rs`, `cargo/deps.rs`, `cargo/manifest.rs`, `cargo/lock.rs`, `cargo/tests.rs`, `report.rs` (R1-F3, R1-F4)
        - parse log seam: `change-detection/lib/src/lib.rs`, `config.rs`, `documentation/frontmatter.rs`, `side.rs`, `change-detection/lib/Cargo.toml` (R1-F3)
        - tests: `change-detection/lib/tests/l1/{declaration_spans,declaration_text,parse_sharing}.rs` (new), `robustness.rs`, `analysis.rs`, `main.rs`
        - docs: `change-detection/docs/report.md`, `change-detection/docs/change-report-v1.schema.json`, `change-detection/docs/dependencies.md`, `.claude/skills/change-detection/SKILL.md`
        - publication: `scripts/skill_links.py` (new), `just/skills.just`, `CLAUDE.md` (R1-F5)
- final verification:
        - `just test` in `change-detection/`: 438 run, 438 passed, 0 skipped; none at or above 5.0 s (R1-F1–R1-F4)
        - `just lint` in `change-detection/`: clean for both crates
        - `just check-tier-coverage change-detection`: 0 stranded
        - `just test` in `tree-hugger/`: 5834 run, 5834 passed, 0 skipped; none at or above 5.0 s (R1-F1 span API)
        - `just lint` in `tree-hugger/`: clean; `just check-tier-coverage tree-hugger`: 0 stranded
        - `just publish-skills` in `change-detection/`, `darkmatter/`, `claudine/`, then a link-resolution script run from `/tmp`: `use-change-detection` 0/17, `use-darkmatter` 0/7, `use-dmls` 0/10, `use-claudine` 0/13 broken (R1-F5)
        - hosted CI cross-OS proof remains CI's responsibility

### Record correction, 2026-11-27 (review 2)

The final-reconciliation entry incorrectly said the repair added no path
code. `scripts/skill_links.py` adds path resolution and comparisons through
`os.path.realpath`, `relpath`, and `commonpath`; the entry now states that
fact. Verification was source inspection and a fresh successful
`just publish-skills /tmp/change-review-2-skills` in `change-detection/`.
This correction does not claim cross-OS execution evidence.

## Implementation of Review Findings #2

> **started at:** 2026-11-27T22:32:29-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-2.md'
- this is iteration 2 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review has one parent finding (R2-F1), no blocked findings, and no `human_in_the_loop` items
- defect class (R2-F1): an enclosing reader loses a region's validity or completeness, and a later decision then reads a missing record as proven absence

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Unreadable manifest regions become dependency additions or removals | fixed | every required child F1.1–F1.20 fixed or clean; discovered F1.21/F1.25 fixed; area `just test` 474/474, none ≥5 s; independent CLI reproduction in both directions shows 0 dependency changes and a Cargo `structured_comparison_unavailable` limit on the unreadable side |
| R2-F1.1 | Package `dependencies` table → integer: withhold absence-based conclusion | fixed | `lib/tests/l1/manifest_regions.rs::normal_table_integer`: serde/regex/engine withheld in both directions (previously removed/added); sibling `tempfile` bump stays `modified`; one located Cargo limit on the bad side |
| R2-F1.2 | `dev-dependencies` / `dev_dependencies` → integer (array for hyphen spelling) | fixed | `dev_table_integer`, `dev_table_array`, `dev_underscore_table_integer`: `tempfile` withheld, `regex` bump kept |
| R2-F1.3 | `build-dependencies` / `build_dependencies` → integer (string for hyphen spelling) | fixed | `build_table_integer`, `build_table_string`, `build_underscore_table_integer`: `cc` withheld, `regex` kept |
| R2-F1.4 | `target.cfg(unix).dependencies` → integer, scoped to that condition/table | fixed | `target_normal_table_integer`: `libc` withheld; same-condition `nix` and cfg(windows) `winapi` stay `modified` |
| R2-F1.5 | Target-conditioned development table, both spellings | fixed | `target_dev_table_integer`, `target_dev_underscore_table_integer`: `nix` withheld, `libc` kept |
| R2-F1.6 | Target-conditioned build table, both spellings | fixed | `target_build_table_integer`, `target_build_underscore_table_integer`: `pkg` withheld, `libc` kept |
| R2-F1.7 | Enclosing `target` table → integer: unknown state for the whole target region | fixed | `target_table_integer`: all four conditioned aliases withheld; unconditioned `regex` bump kept (`Targets::Conditioned` region) |
| R2-F1.8 | One target-condition table → integer: unknown for that condition, others retained | fixed | `target_condition_integer`: cfg(unix) aliases withheld, cfg(windows) `winapi` kept (`Targets::Only` region) |
| R2-F1.9 | `workspace.dependencies` → integer: unknown definition-table state | fixed | `workspace_dependencies_table_integer`: root definition withheld; consumer stays `modified` with `source_class: unresolved` plus `unresolved_inheritance` limit on the unreadable side |
| R2-F1.10 | `workspace` → integer: unknown workspace region; inherited consumers keep uncertainty | fixed | `workspace_table_integer`: same assertions as F1.9 |
| R2-F1.11 | Whole-manifest loader failures (unfinished declaration, duplicate table, trailing content, invalid UTF-8, >8 MiB, read error): no inferred addition/removal | fixed | `manifest_unfinished_declaration`, `manifest_duplicate_table`, `manifest_trailing_invalid_content`, `manifest_invalid_utf8`, `manifest_over_the_size_bound`: every app declaration withheld, valid root bump kept; read-error branch covered by F1.21 |
| R2-F1.12 | Manifest comparison, both directions: no false removal or addition | fixed | `compare_manifests` reports `Added` only when the old side `rules_out` the key and `Removed` only when the new side does; every invalid case above runs bad-as-new and bad-as-old |
| R2-F1.13 | Human summary count counts only established changes | fixed | `cli/tests/l1/loaders.rs::loaders_cargo_unreadable_dependency_table_is_no_dependency_change`: control prints "1 dependency change"; `dependencies = 123` prints none, JSON has 0 changes and the Cargo limit |
| R2-F1.14 | Valid controls: 1 → 2 modification; table absent, explicit empty table, manifest deleted → removal | clean | `control_valid_requirement_change_is_a_modification`, `control_absent_table_removes_its_declarations`, `control_explicit_empty_tables_remove_their_declarations`, `control_deleted_manifest_removes_every_declaration`: removal (addition reversed), no region limit |
| R2-F1.15 | Shared table validator invalid shapes (integer, boolean, float, date, empty string, empty array) distinct from absent/empty | fixed | `normal_table_{integer,boolean,float,date,empty_string,empty_array}`: each diagnosed and withheld, distinct from absent/empty controls |
| R2-F1.16 | Individual dependency-value invalid → modified unresolved, not removal (clean control) | clean | `control_invalid_dependency_value_is_a_modification`: `regex = 123` inside a valid table stays `modified` both directions |
| R2-F1.17 | Package table gating: present-invalid/empty vs absent (clean control) | clean | `control_invalid_or_empty_package_table_keeps_readable_declarations` (invalid package → readable declarations kept, inherited facts unresolved) and `control_absent_package_table_removes_package_declarations` |
| R2-F1.18 | Other shared table consumers (workspace.package, package.metadata.ci.tests, lib/targets) stay clean | clean | code unchanged; existing `table_workspace_package`, `table_package_metadata*`, `table_walk_*`, `cargo_rejected_booleans_and_source_inputs_keep_their_state` pass in the area run |
| R2-F1.19 | R1-F4 repairs (feature lists/scalars, lock rows, membership) stay clean | clean | existing `feature_cells`, `lock_cells`, `lock_unreadable_record_withholds_only_its_name`, `list_*` membership cases pass in the area run |
| R2-F1.20 | Valid sibling and independent results retained; only the unjustified conclusion removed | clean | sibling and configuration changes asserted retained in every invalid case; `unreadable_table_keeps_old_side_relationships`: `cargo_declared` edge kept on the old side only |
| R2-F1.21 | Discovered: a manifest whose capture/read fails was omitted from the side and read as deleted (false removals, false `member_missing`) | fixed | `manifest_read_failure_reports_no_removal`: new `Snapshot::failed()` gives the manifest an unreadable record; no records, one unlocated Cargo limit, no `member_missing` |
| R2-F1.22 | Discovered: both `dev-dependencies` and `dev_dependencies` present | clean | inspection: hyphen table read, `duplicate_key` diagnostic on the underscore one; a duplicate-key case, not a lost-region case |
| R2-F1.23 | Discovered: path-dependency membership from an unreadable table | clean | inspection of `workspace::assign`: falls to `membership_unestablished`, never `standalone` |
| R2-F1.24 | Smell grep (`.ok()`, `unwrap_or_default`, valid-only branches) across the area | clean | Rust source path already sets a file-level limit; frontmatter is not an absence decision; source-inputs and impact edges are positive-only |
| R2-F1.25 | Discovered: non-mapping TOML root returned neither record nor limit | fixed | defensive: now records the same loader-failure limits; TOML cannot produce the shape, so no test is possible |
| R2-F1.26 | Consumer: file-level demotion in `assemble` keyed on any `structured_comparison_unavailable` limit | fixed | now considers only `analysis: config` limits, so the new Cargo region limit does not demote a valid TOML comparison; every invalid case asserts the file row keeps `analysis: toml` and its config changes |

### Progress

- starting the work on 'R2-F1: Unreadable manifest regions become dependency additions or removals' at 22:34:58
        - delegated to one foreground `rust-developer` subagent with the full child table and recurrence list; the orchestrator owned this log
        - discovered: the manifest readers recorded a located diagnostic but dropped the rejected table, and `compare_manifests` treated any key missing from one side as added or removed
        - completed: new `Unread` regions in `cargo/manifest.rs` (scope, table, and target: every target, every conditioned target, or one condition), recorded with a located Cargo `structured_comparison_unavailable` limit when the shared table validator rejects a table, or for the whole manifest when it fails to load
        - completed: `CargoSide::rules_out` gates additions on the old side and removals on the new side, the same pattern as the R1-F4 lock repair
        - discovered and fixed R2-F1.21: a manifest whose capture failed was left out of the side and read as deleted; `Snapshot::failed()` now gives it an unreadable record, which also makes the loader's read-error branch reachable
        - discovered and fixed R2-F1.26: `assemble` demoted a file to file-level analysis on any analyzer's `structured_comparison_unavailable` limit; it now looks only at configuration limits
        - mutation check by the subagent: with the guard disabled, 28 of the 35 new module tests failed (every invalid case) and the 7 controls passed; the guard was then restored
        - decision: reuse the existing `structured_comparison_unavailable` code with `analysis: cargo` instead of adding a limit code, so the report schema is unchanged (the review asked for no new public format); the alternative, a dedicated limit code, would need a schema change for no extra caller information
        - decision: `ANALYZER_VERSION` stays `1`; the whole `change-detection/` tree is untracked and has never been released, so no published report exists to be distinguished from this output (this matches the R1 repairs)
        - docs: `change-detection/docs/report.md` describes how an unreadable region withholds additions and removals, and how a configuration limit differs from a Cargo limit; the repo skill lists the new test module; `just publish-skills /tmp/change-r2-skills` succeeded
        - orchestrator verification: read the guard and region code; ran the area gates; reproduced the review's `dependencies = 123` case with the built `change` binary in both directions: 0 dependency changes and a Cargo limit on the unreadable side (`new`, then `old`); the plain output had no dependency-change line; the valid-to-valid control also had 0 changes
- work completed for 'R2-F1: Unreadable manifest regions become dependency additions or removals' at 23:02:10

### Completion Report

- outcome: **complete**; elapsed about 31 minutes (22:32:29 → about 23:04)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 26 (R2-F1.1–F1.20 required, F1.21–F1.26 discovered): 17 fixed, 9 clean, 0 open
- open finding or child IDs: none
- no `human_review_items` were needed: the one public-facing choice (reusing an existing limit code) is one the review recommended
- no deferred performance measurement: no test reached 5 s
- cross-OS: the repair adds no path handling, `#[cfg]`, or OS-specific code (in-memory region bookkeeping and a trait method), so no cross-check was run; hosted CI remains the cross-OS proof
- changed files:
        - `change-detection/lib/src/cargo/manifest.rs`: the `Unread` region type, recorded by the table readers (R2-F1.1–F1.10, F1.15)
        - `change-detection/lib/src/cargo.rs`: the `ManifestRecord.unreadable` flag, `CargoSide.unread`/`rules_out`, the loader-failure limit, records for failed-capture manifests, and the guarded comparison (R2-F1.11, F1.12, F1.21, F1.25)
        - `change-detection/lib/src/side.rs`, `change-detection/lib/src/capture/snapshot.rs`: `Snapshot::failed()` (R2-F1.21)
        - `change-detection/lib/src/lib.rs`: file-level demotion uses only configuration limits (R2-F1.26)
        - `change-detection/lib/tests/l1/manifest_regions.rs` (new, 35 tests) and `change-detection/lib/tests/l1/main.rs` (one `mod` line)
        - `change-detection/cli/tests/l1/loaders.rs`: one CLI wiring test (R2-F1.13)
        - `change-detection/docs/report.md`; `.claude/skills/change-detection/SKILL.md`
- final verification:
        - `just test` in `change-detection/`: 474 passed, 0 skipped, none at or above 5.0 s (load average about 10–15); verifies every R2-F1 row and all previous repairs
        - `just lint` in `change-detection/`: both crates passed
        - `just check-tier-coverage change-detection`: 0 stranded; the new module is in a declared binary
        - `just publish-skills /tmp/change-r2-skills` (subagent): succeeded
        - CLI reproduction script `/tmp/cd-r2-repro/run.sh` (orchestrator): verifies R2-F1.1, F1.12 and F1.13 end to end

## Implementation of Review Findings #3

> **started at:** 2026-11-28T01:28:58-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-3.md'
- this is iteration 3 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- note on prior interrupted attempt (`2026-11-27T23:10:24-08:00`): an earlier session landed the core code, unit/L1 tests, and topic-page edits in commit `a1c0a47e` before stopping without completing verification, schema sync, caller-skill publication, or closing metadata; this run audits every row independently, repairs every remaining gap, and completes all verification gates
- defect class (R3-F1): a result identity omits context that a downstream analyzer uses to accept, normalize, or classify an input, so two analyses with different results share one identity

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | Comparison identity omits root-sensitive documentation interpretation | pending | |
| R3-F1.1 | Old-side frontmatter normalization: in-root absolute declaration, original vs relocated → identity binds the changed interpretation | pending | |
| R3-F1.2 | New-side frontmatter normalization: same → identity binds it | pending | |
| R3-F1.3 | Diagnostic projection / merge_sides: both-sides invalid-entry after relocation → identity distinguishes it | pending | |
| R3-F1.4 | Committed comparison identity, A vs B → distinct when interpretation differs | pending | |
| R3-F1.5 | Staged comparison identity, A vs B → distinct | pending | |
| R3-F1.6 | Worktree comparison identity, A vs B → distinct | pending | |
| R3-F1.7 | Bare repository (no worktree root) → distinguished from in-root interpretation | pending | |
| R3-F1.8 | options_digest / complete's identity composition → carries the semantic context into the final identity | pending | |
| R3-F1.9 | Relative and dot-segment declarations → stable identity across original, relocated, bare (preserve) | pending | |
| R3-F1.10 | Root-independent analyzers (Rust, Cargo, config, source) → content-based, no root use (preserve) | pending | |
| R3-F1.11 | Source acquisition and side identities → bound by captured entries (preserve) | pending | |
| R3-F1.12 | Supplied test-input facts → bound in identity (preserve) | pending | |
| R3-F1.13 | Identity comments, report.md formula, overview.md cache-key claim, schema description, caller skill → updated and published | pending | |

### Progress

- starting the work on 'R3-F1: Comparison identity omits root-sensitive documentation interpretation' at 01:32:30
        - audited the code landed in commit `a1c0a47e` (`capture/identity.rs`, `documentation.rs`, `documentation/frontmatter.rs`, `lib.rs`, `tests/l1/root_interpretation.rs`, `docs/report.md`, `docs/overview.md`, `.claude/skills/change-detection/SKILL.md`) against `sniff::filesystem::docs::normalize_blast_radius_path` and every production call site in `change-detection/`
        - sibling sweep: confirmed no other analyzer (`config`, `cargo`, `source`, `impact`) reads `repo_root`, `current_dir`, or host filesystem paths; only `documentation` reads content through `repo_root`
        - discovered two unfinished R3-F1.13 gaps: `change-detection/docs/change-report-v1.schema.json`'s `comparison_id.description` still omitted root interpretation, and `~/.claude/skills/use-change-detection/` had not been republished since iteration 1
        - strengthening `tests/l1/root_interpretation.rs` to also assert stable side `inventory_id`s (R3-F1.11), equal root-independent `files`/`declarations` across locations (R3-F1.10), no leaked absolute path in serialized JSON, staged-mode relative portability (R3-F1.9), and unchanged-target absolute rejection (R3-F1.3)
