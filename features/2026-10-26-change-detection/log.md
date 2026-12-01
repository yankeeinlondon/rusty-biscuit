---
implementation_1: "2026-11-27T20:48:50-08:00"
implementation_2: "2026-11-27T22:32:29-08:00"
implementation_3: "2026-11-28T01:28:58-08:00"
implementation_4: "2026-11-28T18:42:52-08:00"
implementation_5: "2026-11-28T19:15:34-08:00"
implementation_6: "2026-11-28T22:13:35-08:00"
implementation_7: "2026-11-28T23:27:22-08:00"
implementation_8: "2026-11-29T00:37:26-08:00"
implementation_9: "2026-11-29T02:08:38-08:00"
implementation_10: "2026-11-29T11:36:26-08:00"
implementation_11: "2026-11-29T12:21:43-08:00"
implementation_12: "2026-11-29T13:29:38-08:00"
implementation_13: "2026-11-29T14:55:12-08:00"
implementation_14: "2026-11-29T16:08:24-08:00"
implementation_15: "2026-11-29T17:51:47-08:00"
implementation_16: "2026-11-29T18:34:06-08:00"
implementation_17: "2026-11-29T19:10:21-08:00"
implementation_18: "2026-11-29T19:22:33-08:00"
implementation_19: "2026-11-29T20:02:14-08:00"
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
| R3-F1 | Comparison identity omits root-sensitive documentation interpretation | fixed | every child R3-F1.1–R3-F1.13 verified fixed or clean; macOS `just test` 494/494 (0 ≥ 5.0 s), `just lint` clean, `just check-tier-coverage` 0 stranded, native Windows `just cross-check change-detection --os windows` 462/462 (0 ≥ 5.0 s), shipped CLI reproduction passed across committed/staged/worktree/bare/relative, caller skill republished |
| R3-F1.1 | Old-side frontmatter normalization: in-root absolute declaration, original vs relocated → identity binds the changed interpretation | fixed | `lib/tests/l1/root_interpretation.rs::root_interpretation_old_side_absolute_entry_distinguishes_a_relocated_copy`; `documentation::tests::documentation_records_how_each_side_interpreted_rooted_entries` |
| R3-F1.2 | New-side frontmatter normalization: same → identity binds it | fixed | `lib/tests/l1/root_interpretation.rs::root_interpretation_new_side_absolute_entry_distinguishes_a_relocated_copy`; `documentation::tests::documentation_records_how_each_side_interpreted_rooted_entries` |
| R3-F1.3 | Diagnostic projection / merge_sides: both-sides invalid-entry after relocation → identity distinguishes it | fixed | `root_interpretation_committed_absolute_entry_distinguishes_relocated_and_bare_copies` and `root_interpretation_unchanged_target_absolute_entry_distinguishes_diagnostic_on_relocation` assert `SideOrBoth::Both` `blast_radius_invalid_entry` replaces in-root interpretation with a distinct `comparison_id` |
| R3-F1.4 | Committed comparison identity, A vs B → distinct when interpretation differs | fixed | `root_interpretation_committed_absolute_entry_distinguishes_relocated_and_bare_copies`; shipped CLI committed reproduction (`32e23f...` vs `2bc6d7...`) |
| R3-F1.5 | Staged comparison identity, A vs B → distinct | fixed | `root_interpretation_staged_absolute_entry_distinguishes_a_relocated_copy`; shipped CLI staged reproduction |
| R3-F1.6 | Worktree comparison identity, A vs B → distinct | fixed | `root_interpretation_worktree_absolute_entry_distinguishes_a_relocated_copy`; shipped CLI worktree reproduction |
| R3-F1.7 | Bare repository (no worktree root) → distinguished from in-root interpretation | fixed | `root_interpretation_committed_absolute_entry_distinguishes_relocated_and_bare_copies` and `root_interpretation_unchanged_target_absolute_entry_distinguishes_diagnostic_on_relocation` (bare differs from original and shares identity with relocated when both produce identical `blast_radius_invalid_entry` reports); shipped CLI bare reproduction |
| R3-F1.8 | options_digest / complete's identity composition → carries the semantic context into the final identity | fixed | `documentation::match_documents` returns `RootedDeclarations` (`BTreeSet<(Side, String, String)>`); `assemble` calls `capture::bind_root_interpretation` to fold `"root_interpretation"` into `comparison_id` only when rooted entries exist and leaves partial/failed comparisons without `comparison_id`; verified by all 10 `root_interpretation::*` tests and no absolute-path leak check |
| R3-F1.9 | Relative and dot-segment declarations → stable identity across original, relocated, bare (preserve) | clean | `root_interpretation_relative_entries_keep_one_committed_identity_everywhere`, `root_interpretation_relative_entries_keep_one_staged_identity_when_relocated`, `root_interpretation_relative_entries_keep_one_worktree_identity_when_relocated`, `documentation::tests::documentation_records_no_root_interpretation_for_relative_entries`, and shipped CLI relative control (equal reports excluding local `repository`) |
| R3-F1.10 | Root-independent analyzers (Rust, Cargo, config, source) → content-based, no root use (preserve) | clean | production sweep confirmed no `repo_root`, `current_dir`, or host-path reads outside `documentation`; `assert_root_independent_facts_equal` in `root_interpretation.rs` verifies identical `files` and `declarations` across original, relocated, and bare copies |
| R3-F1.11 | Source acquisition and side identities → bound by captured entries (preserve) | clean | `assert_root_independent_facts_equal` and shipped CLI reproduction confirm `base.inventory_id` and `head.inventory_id` stay identical across original, relocated, and bare copies while `comparison_id` changes |
| R3-F1.12 | Supplied test-input facts → bound in identity (preserve) | clean | `root_interpretation_identity_still_binds_supplied_test_input_facts` confirms `comparison_id` still changes with supplied facts alongside a rooted declaration |
| R3-F1.13 | Identity comments, report.md formula, overview.md cache-key claim, schema description, caller skill → updated and published | fixed | `capture/identity.rs`, `docs/report.md`, `docs/overview.md`, `docs/change-report-v1.schema.json` (`comparison_id.description`), and `.claude/skills/change-detection/SKILL.md` updated; `just -f change-detection/justfile publish-skills` published `~/.claude/skills/use-change-detection/` with verified links, updated `report.md`, and byte-identical `change-report-v1.schema.json` |

### Progress

- starting the work on 'R3-F1: Comparison identity omits root-sensitive documentation interpretation' at 01:32:30
        - audited the code landed in commit `a1c0a47e` (`capture/identity.rs`, `documentation.rs`, `documentation/frontmatter.rs`, `lib.rs`, `tests/l1/root_interpretation.rs`, `docs/report.md`, `docs/overview.md`, `.claude/skills/change-detection/SKILL.md`) against `sniff::filesystem::docs::normalize_blast_radius_path` and every production call site in `change-detection/`
        - design decision recorded: bind the *outcome* (`[side, raw, normalized]`, sorted/deduplicated) of rooted `blast_radius` entries rather than hashing the checkout root path or the full report; repositories with only relative declarations omit `"root_interpretation"`. Slash-separated relative control paths preserve both the analysis and the comparison ID across hosts. A native relative spelling can keep the same ID while producing different effects or diagnostics, while two locations that reject a rooted entry identically (relocated + bare) share one identity and never leak host paths into report fields; no schema shape change and no `ANALYZER_VERSION` bump (unreleased crate, matching R1/R2)
        - sibling sweep: confirmed no other analyzer (`config`, `cargo`, `source`, `impact`) reads `repo_root`, `current_dir`, or host filesystem paths; only `documentation` reads content through `repo_root`, and `parse_sharing.rs` confirms unchanged Markdown documents are still parsed once while reusing cached `rooted` records per side
        - discovered and fixed two unfinished R3-F1.13 gaps: updated `change-detection/docs/change-report-v1.schema.json`'s `comparison_id.description` to include root interpretation of rooted `blast_radius` paths, and republished `~/.claude/skills/use-change-detection/` via `just -f change-detection/justfile publish-skills`
        - strengthened `change-detection/lib/tests/l1/root_interpretation.rs` to also assert stable side `inventory_id`s (R3-F1.11), equal root-independent `files`/`declarations` across locations (R3-F1.10), no leaked absolute path (raw, JSON-escaped, or slash-normalized) in serialized JSON, staged-mode relative portability (R3-F1.9), and unchanged-target absolute rejection (R3-F1.3)
        - verified on macOS (`just test` 494/494, `just lint`, `just check-tier-coverage`), on native Windows (`just cross-check change-detection --os windows`, 462/462 passed, 0 ≥ 5.0 s, confirming `is_absolute() || has_root()` and `cfg!(windows)` slash normalization), and with an independent shipped CLI reproduction across committed, staged, worktree, bare, and relative controls
- work completed for 'R3-F1: Comparison identity omits root-sensitive documentation interpretation' at 01:45:48

### Completion Report

- outcome: **complete**; elapsed about 17 minutes (01:28:58 → 01:46)
- parent findings: total 1 = fixed 1 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- child rows: 13 required (R3-F1.1–R3-F1.13): 9 fixed, 4 clean, 0 open
- open finding or child IDs: none
- no `human_review_items` needed: binding the normalized outcome of rooted `blast_radius` entries fits the review's recommendation and preserves schema version 1 and relative-path portability
- no deferred performance measurement: 0 tests reached 5.0 s on macOS or native Windows
- verified repairs:
        - R3-F1 (R3-F1.1–R3-F1.13): `documentation::match_documents` collects every rooted `blast_radius` entry's `(side, raw, normalized)` outcome using Sniff's exact `is_absolute() || has_root()` predicate and `/`-spelled normalization; `assemble` calls `capture::bind_root_interpretation` to include `"root_interpretation"` in `comparison_id` when rooted entries exist, leaving side `inventory_id`s unchanged and partial/failed reports without `comparison_id`. Slash-separated relative control paths preserve both the analysis and the comparison ID across hosts. Native relative spellings can produce different reports with the same comparison ID; comments, `docs/report.md`, `docs/overview.md`, `docs/change-report-v1.schema.json`, repo skill, and published `~/.claude/skills/use-change-detection/` caller skill describe rooted-path binding. The guidance still overstates portability for native relative paths
- changed files:
        - core repair (landed in `a1c0a47e`, audited and verified here): `change-detection/lib/src/documentation/frontmatter.rs`, `change-detection/lib/src/documentation.rs`, `change-detection/lib/src/documentation/tests.rs`, `change-detection/lib/src/capture/identity.rs`, `change-detection/lib/src/capture.rs`, `change-detection/lib/src/lib.rs`, `change-detection/lib/tests/l1/main.rs`, `change-detection/docs/report.md`, `change-detection/docs/overview.md`, `.claude/skills/change-detection/SKILL.md`
        - completed in this run (`89df2476` + skill publication): `change-detection/docs/change-report-v1.schema.json` (updated `comparison_id.description` for R3-F1.13), `change-detection/lib/tests/l1/root_interpretation.rs` (strengthened coverage for R3-F1.3, R3-F1.9, R3-F1.10, R3-F1.11, and Windows-safe no-leak assertions), `~/.claude/skills/use-change-detection/` (republished via `just publish-skills`)
- final verification:
        - `just -f change-detection/justfile test` (macOS, load avg 4.67): 494 tests run, 494 passed, 0 skipped, none at or above 5.0 s (verifies R3-F1.1–R3-F1.12 and all prior repairs)
        - `just -f change-detection/justfile lint` (macOS): clean for `change-detection` and `change-detection-cli`
        - `just check-tier-coverage change-detection`: 0 stranded tests
        - `just cross-check change-detection --os windows` (native Windows rig `build-win`, archive mode): 462 tests run, 462 passed, 0 skipped, none at or above 5.0 s (verifies cross-OS path normalization and all 10 `root_interpretation::*` tests on native Windows)
        - `just -f change-detection/justfile publish-skills`: published `use-change-detection` to `~/.claude/skills/use-change-detection/` with all links verified; `cmp -s` confirmed bundled `change-report-v1.schema.json` matches source byte-for-byte and `report.md` includes `"root_interpretation"` (verifies R3-F1.13)
        - independent shipped CLI reproduction (`target/debug/change`, `repro_r3_f1.sh`): verified committed (original vs relocated vs bare), staged (original vs relocated), worktree (original vs relocated), and committed relative controls end-to-end with zero absolute path leakage (verifies R3-F1.1–R3-F1.7, R3-F1.9, R3-F1.11)

### Record correction, 2026-11-28

Iteration 3 overstated portability for repositories with relative
`blast_radius` declarations. Review 4 ran the same two fixed Git commits
with `src\lib.rs` through `change` on macOS and native Windows. Both
reported the same side and comparison identities. macOS reported an
unresolved declaration and Windows reported two documentation effects.
The original/relocated checks on one host remain valid. A forward-slash
control kept both its comparison identity and its effects across hosts.
[Review 4 reproduction](review-4.md#r4-f2-medium-comparison-identity-omits-native-interpretation-of-relative-documentation-paths)


## Implementation of Review Findings #4

> **started at:** 2026-11-28T18:42:52-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-4.md'
- this is iteration 4 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- no blocked findings or open human rulings exist in `review-4.md`; all three findings (R4-F1, R4-F2, R4-F3) are unblocked
- note on prior interrupted attempt (`2026-11-28T01:58:52-08:00`): an earlier session staged code, test, and doc edits for R4-F1, R4-F2, and R4-F3 before stopping without completing reconciliation, full verification, native Windows cross-checks, caller-skill publication, or closing metadata; this session independently audits every finding and sibling site, repairs any gaps, and completes all verification gates and closing records

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R4-F1 | Staging-only paths trigger effects in the worktree comparison | fixed | every required child R4-F1.1–R4-F1.7 verified fixed or clean; single `changed_paths_by_side` excludes `FileKind::UnchangedOnDisk`; macOS `just test` 520/520 (0 ≥ 5.0 s), Windows `cross-check` 485/485 (0 ≥ 5.0 s), end-to-end CLI repro passed |
| R4-F1.1 | File inventory and per-file analysis: restored edit and undone addition retain staging information and file rows | clean | `capture::capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits`: both rows stay in `files` as `unchanged_on_disk` with `staging.staged == true` and `staged_entry` preserved, zero declarations |
| R4-F1.2 | Documentation matcher on old and new sides: restored edit and absent addition emit zero change effects and continue normal target-existence checks (`blast_radius_unresolved` for absent addition) | fixed | `documentation::match_documents` consumes `changed_paths_by_side`; verified 0 doc effects and `blast_radius_unresolved` on `both` sides for absent staged addition in `capture::capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits` and CLI repro |
| R4-F1.3 | Declared Cargo `source-inputs` effects: neither staging-only path triggers `candidate` effects | fixed | `impact::declared_source_inputs` consumes `changed_paths_by_side`; verified 0 `candidate` effects in worktree mode (3 in staged control) in `capture::capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits` and CLI repro |
| R4-F1.4 | Supplied test-input relationship and completeness decisions: staging-only paths need no coverage and produce no `test_input` effect or `test_input_facts_incomplete` limit | fixed | `impact::bind_test_input_facts` consumes `changed_paths_by_side`; verified both empty-coverage and covered-reference worktree calls emit 0 `test_input` effects and 0 `test_input_facts_incomplete` limits (staged controls emit 3 each) |
| R4-F1.5 | Reverse Cargo consumers and file-local Rust effects: keep using final disk bytes, zero Cargo-dependent or file-local effects for restored changes | clean | `assemble` already skipped `UnchangedOnDisk` in per-file analysis and `changed_packages`; verified 0 `cargo_declared` and 0 `file_local` effects in worktree mode while staged control emits both |
| R4-F1.6 | Human summary and effect listing (`--plain`): count or label staging-only rows accurately and show only effects of compared content | fixed | `cli/src/render.rs::changes_line` separates `unchanged_on_disk` (`"No changed files (2 unchanged on disk)."` / `"1 changed file: 1 modified (1 unchanged on disk)."`); verified by `render::tests::unchanged_on_disk_rows_are_labeled_separately_from_changed_files`, `cli::plain_worktree_staging_only_rows_summarize_accurately_with_no_effects`, and CLI repro |
| R4-F1.7 | Positive control in staged comparison: retain staged effects and old-side behavior for genuine deletions and renames | clean | staged control in `capture::capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits` asserts 3 doc effects, 3 candidate effects, old/new Cargo edges, file-local edge, and 3 test-input facts/limits; deletion/rename controls pass in full suite |
| R4-F2 | Comparison identity omits native interpretation of relative documentation paths | fixed | every required child R4-F2.1–R4-F2.8 and discovered R4-F2.9 verified fixed or clean on both macOS and native Windows (`build-win`); caller skill republished and verified |
| R4-F2.1 | Old and new documentation parsing and projection: bind native interpretation of `src\lib.rs` on each side | fixed | `documentation::tests::documentation_records_native_interpretation_for_backslash_and_drive_prefix_entries` and `root_interpretation_native_backslash_binds_platform_outcome_{committed,staged,worktree}` pass on macOS (`Some("src\\lib.rs")`, unresolved) and native Windows (`Some("src/lib.rs")`, 2 effects) |
| R4-F2.2 | Drive-prefixed path classification (`C:src/lib.rs`): bind differing interpretations of drive-relative prefix spellings | fixed | same unit test and `root_interpretation_drive_prefix_binds_platform_outcome_{committed,staged,worktree}` pass on macOS (`Some("C:src/lib.rs")`, unresolved) and native Windows (`None`, `blast_radius_invalid_entry` both sides) |
| R4-F2.3 | Committed comparison ID: keep captured side identities and distinguish differing native analyses | fixed | `root_interpretation_native_backslash_binds_platform_outcome_committed`, `root_interpretation_drive_prefix_binds_platform_outcome_committed`, and `root_interpretation_dot_drive_prefix_binds_platform_outcome_committed` verify generation-1 Unix vs Windows IDs differ while side `inventory_id`s stay bound to captured entries on both macOS and Windows |
| R4-F2.4 | Staged and worktree IDs: bind interpreted relative paths in both modes | fixed | `root_interpretation_{native_backslash,drive_prefix,dot_drive_prefix}_binds_platform_outcome_{staged,worktree}` pass on macOS and native Windows |
| R4-F2.5 | No-root and rooted cases: cover native relative interpretation in bare mode and retain verified rooted behavior | fixed | unit test (`run_with_root(..., None)`), bare assertions inside `*_committed` tests, and all existing rooted-path tests pass on macOS and native Windows |
| R4-F2.6 | Portable relative-path control (`./src/./lib.rs`): preserve stable IDs and equal effects across hosts | clean | `documentation_records_no_path_interpretation_for_portable_relative_entries` and `root_interpretation_portable_relative_control_keeps_unbound_cross_host_identity_{committed,staged,worktree}` assert unbound generation-1 `comparison_id` and equal effects on macOS and native Windows |
| R4-F2.7 | Other analyzers and supplied test-input options: preserve their identities | clean | `rg` of `std::path` confirmed only `documentation` parses content through native `Path` (`cargo/paths.rs` is byte-native); `root_interpretation_identity_still_binds_supplied_test_input_facts` passes on macOS and Windows |
| R4-F2.8 | Identity guidance and cache-key use: update report reference, overview, schema, repo skill, and published caller skill to describe interpretation input and portability conditions | fixed | updated `docs/report.md`, `docs/overview.md`, `README.md`, `docs/change-report-v1.schema.json`, `.claude/skills/change-detection/SKILL.md`; `just -f change-detection/justfile publish-skills` republished `~/.claude/skills/use-change-detection/` with verified links, updated `report.md` (`path_interpretation`, `./C:src/lib.rs`), and byte-identical schema |
| R4-F2.9 | Discovered sibling: dot-prefixed drive spelling (`./C:src/lib.rs`) whose leading `.` removal by Sniff exposes a Windows drive prefix on the normalized `PathBuf` | fixed | `is_context_sensitive_path(raw, &entry.path)` checks `has_drive_prefix` on both `raw` and normalized `entry.path`; verified on macOS and native Windows via `documentation_records_native_interpretation_for_backslash_and_drive_prefix_entries` and `root_interpretation_dot_drive_prefix_binds_platform_outcome_{committed,staged,worktree}` |
| R4-F3 | Inherited dependency diagnostics point to the wrong manifest field or span | fixed | every required child R4-F3.1–R4-F3.9 verified fixed or clean; `SourceOrigin` bundles declaring `Doc` and `DepDecl` with `DepSpec`; macOS `just test` 520/520, Windows `cross-check` 485/485, CLI repro passed |
| R4-F3.1 | Source conflict reached through inheritance: report workspace definition's actual field and span on the correct side | fixed | `robustness::cargo_inherited_source_conflict_uses_workspace_field_and_span_both_sides`: 1 `invalid_field` on `Cargo.toml` `["workspace", "dependencies", "pkg", "path"]` at `(5, 16)` in both forward (`new`) and reversed (`old`) directions |
| R4-F3.2 | Source omission for inherited Git dependencies: use actual workspace field and value span once, keep locator omitted | fixed | `robustness::cargo_inherited_git_locator_omission_uses_workspace_field_and_span`: 1 `locator_omitted` on `Cargo.toml` `["workspace", "dependencies", "pkg", "git"]` at `(5, 15)` with `locator == None` |
| R4-F3.3 | Source omission for inherited registry indexes: use actual workspace field and value span once, keep locator omitted | fixed | `robustness::cargo_inherited_registry_index_locator_omission_uses_workspace_field_and_span`: 1 `locator_omitted` on `Cargo.toml` `["workspace", "dependencies", "pkg", "registry-index"]` at `(5, 41)` |
| R4-F3.4 | Workspace definition read directly by the resolver: emit separate `workspace` and `dependencies` field segments | fixed | `decl_field` emits `["workspace", "dependencies", alias]`; verified across conflict, locator omissions, and `robustness::cargo_workspace_definition_forbidden_optional_uses_separate_segments` |
| R4-F3.5 | Direct declarations in normal, development, build, and target tables: preserve declaring document and use actual key (`git` / `registry-index`) for locator diagnostics | fixed | `robustness::manifest_invalid_locator` and `robustness::cargo_direct_dependency_tables_use_declaring_manifest_and_actual_locator_key` verify normal, dev, build, and `target.'cfg(unix)'.{dependencies,dev-dependencies,build-dependencies}` conflicts plus `git` and `registry-index` locator keys on `member/Cargo.toml` |
| R4-F3.6 | Manifest shape validation and missing/default controls (`git = 123`, `git = ""`, absent definition, valid Git definition): retain outcomes | clean | `robustness::cargo_inherited_shape_controls_keep_workspace_field_and_span` and `robustness::cargo_inherited_valid_and_missing_definition_controls_keep_attribution` pass on macOS and Windows |
| R4-F3.7 | Inherited semantic limits and rejected member overrides: preserve attribution to the declaring manifest | clean | `robustness::cargo_inherited_path_limits_keep_root_and_member_spans` (external + unresolved path limits on `Cargo.toml:5` and `member/Cargo.toml:16`) and `robustness::cargo_inherited_member_override_keeps_member_attribution` (`member/Cargo.toml:16`) pass on macOS and Windows |
| R4-F3.8 | Lockfile locator omission: preserve independent lockfile location | clean | `robustness::lock_record_invalid_locator` (`Cargo.lock` `["package", "source"]`) passes in macOS and Windows suites |
| R4-F3.9 | Text and machine projections: both JSON and stderr text use the same corrected diagnostic | fixed | `cli/tests/l1/loaders.rs::loaders_cargo_inherited_source_conflict_reports_workspace_location_once` and end-to-end CLI repro assert single `Cargo.toml:5:<col>` in JSON and plain stderr with no line-6 EOF clamp |

### Progress

- starting the work on 'R4-F1: Staging-only paths trigger effects in the worktree comparison' at 02:00:42
        - defect class: treating an inventory row retained only to explain staging state as a content change when selecting downstream effects or summarizing changed files
        - sibling sweep across `change-detection/` found three sites consuming `files` without filtering `FileKind::UnchangedOnDisk`: `documentation::Matcher::new` (line 150), `assemble`'s `changed_paths` loop (line 340, feeding `impact::declared_source_inputs` and `impact::bind_test_input_facts`), and `cli/src/render.rs::changes_line` (line 162); `assemble`'s per-file loop (line 231) and `changed_packages` (line 356) already filtered `UnchangedOnDisk`
        - completed: extracted `changed_paths_by_side(&files)` in `change-detection/lib/src/lib.rs` (excluding `FileKind::UnchangedOnDisk`) and fed that single set into `documentation::match_documents`, `impact::declared_source_inputs`, and `impact::bind_test_input_facts`
        - completed: updated `change-detection/cli/src/render.rs::changes_line` so `unchanged_on_disk` rows are labeled separately rather than counted as changed files (`"No changed files (2 unchanged on disk)."` / `"1 changed file: 1 modified (1 unchanged on disk)."`)
        - added tests: `capture::capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits` (covering R4-F1.1–F1.5 and F1.7 with restored edit, undone addition, docs, `source-inputs`, Cargo dependents, file-local Rust, supplied test-input facts empty & covered, and staged positive control), `render::tests::unchanged_on_disk_rows_are_labeled_separately_from_changed_files`, and `cli::plain_worktree_staging_only_rows_summarize_accurately_with_no_effects` (R4-F1.6)
        - focused verification: `cargo nextest run -p change-detection -E 'test(staging_only) | test(unchanged_on_disk) | test(documentation::tests)'` (34/34 passed, max 0.163 s) and `cargo nextest run -p change-detection-cli -E 'test(staging_only) | test(unchanged_on_disk)'` (2/2 passed, max 1.116 s)
- work completed for 'R4-F1: Staging-only paths trigger effects in the worktree comparison' at 02:12:44
- starting the work on 'R4-F2: Comparison identity omits native interpretation of relative documentation paths' at 02:12:45
        - defect class: omitting host- or root-dependent interpretation context from the comparison identity when a downstream analyzer parses or normalizes captured input with native platform path semantics
        - sibling sweep: grepped `std::path::` across `change-detection/lib/src/`; confirmed `documentation` is the only analyzer interpreting repository content through native `Path` rules (`cargo/paths.rs` uses byte-native `/` helpers and explicitly rejects leading `/`, `\`, and `<letter>:`)
        - completed: replaced `RootedDeclarations` / `slash_spelled` with `PathInterpretations = BTreeSet<(Side, String, Option<String>)>` reusing `documentation::relative_target(&entry.path)` (`Option<String>`, `None` when rejected as invalid); `is_context_sensitive_path` matches rooted paths (`is_absolute() || has_root()`), backslash-bearing paths (`contains('\\')`), and Windows drive prefixes (`<ascii_alpha>:`), omitting portable slash-separated relative paths so they keep one cross-host identity
        - completed: updated `capture::identity::bind_path_interpretation` to fold `"path_interpretation"` (`[[side, raw, target_or_null], ...]`) into `comparison_id` when present; updated `docs/report.md` (including cross-host comparison instructions), `docs/overview.md`, `README.md`, `docs/change-report-v1.schema.json`, and `.claude/skills/change-detection/SKILL.md`
        - added tests: `documentation::tests::documentation_records_native_interpretation_for_backslash_and_drive_prefix_entries` and L1 tests `root_interpretation_native_backslash_binds_platform_outcome_in_all_modes`, `root_interpretation_drive_prefix_binds_platform_outcome_in_all_modes`, and `root_interpretation_portable_relative_control_keeps_unbound_cross_host_identity` (covering Committed, Staged, Worktree, and Bare modes with generation-1 Unix vs Windows identity assertions)
        - focused verification: `cargo nextest run -p change-detection -E 'test(root_interpretation) | test(documentation::tests)'` (45/45 passed in 4.346 s, max 0.240 s); native Windows verification queued in final cross-check step
- work completed for 'R4-F2: Comparison identity omits native interpretation of relative documentation paths' at 02:17:45
- starting the work on 'R4-F3: Inherited dependency diagnostics point to the wrong manifest field or span' at 02:17:46
        - defect class: attributing an invalid value diagnostic to a field path or source span taken from a different declaration or manifest than the one containing the value
        - sibling sweep: audited every `.diagnostic(` and `.limit(` call across `cargo/{deps,manifest,shape,workspace,targets,lock}.rs` and `cargo.rs`; confirmed `cargo/workspace.rs`, `cargo/manifest.rs`, `cargo/targets.rs`, `cargo/lock.rs`, and `cargo.rs` (`edition_of`, `check_inherited_version`) all pair each span with its owning `Doc`; defects are localized in `cargo/deps.rs` (`inherited` passing `member` `DepDecl` alongside `root_doc` into `source`, `decl_field` emitting `"workspace.dependencies"` as one segment, and `source`'s `locate` closure hardcoding `"source"` instead of `"git"` / `"registry-index"`)
        - completed: introduced `SourceOrigin<'a>` in `change-detection/lib/src/cargo/deps.rs` to bundle declaring `Doc`, directory, `DepDecl`, and `DepSpec` together; `inherited` now passes the workspace root's `definition_decl` alongside `root_doc` so source conflicts (`path` + `git`) and omitted locators (`git` / `registry-index`) emit the workspace manifest's field path and span and collapse cleanly under `Report::normalize`, while resolution limits (`external_dependency`, `unresolved_path_dependency`) keep `self.doc` and `consumer_at`
        - completed: updated `decl_field` to emit separate `["workspace", "dependencies", alias]` segments instead of `["workspace.dependencies", alias]`, and updated `source`'s `locate` closure to emit the actual key (`"git"` or `"registry-index"`) instead of `"source"`
        - added and updated tests: updated `robustness::manifest_invalid_locator` (`["dependencies", "remote", "git"]`), added `cargo_inherited_source_conflicts_and_omissions_use_workspace_field_and_span`, `cargo_direct_dependency_tables_use_declaring_manifest_and_actual_locator_key`, `cargo_inherited_controls_limits_and_member_overrides_keep_their_attribution` in `lib/tests/l1/robustness.rs`, and `loaders_cargo_inherited_source_conflict_reports_workspace_location_once` in `cli/tests/l1/loaders.rs`
- work completed for 'R4-F3: Inherited dependency diagnostics point to the wrong manifest field or span' at 02:24:30
- starting independent audit, sibling sweep, and final verification gates at 18:42:52
        - audited all staged edits (later committed by the harness as `75c6281ee`) against `review-4.md`, `spec.md`, Sniff's `normalize_blast_radius_path`, and every sibling consumer across `change-detection/`
        - discovered and fixed R4-F2.9: `./C:src/lib.rs` (whose leading `.` Sniff strips before `relative_target` re-parses `entry.path` with native `Path::components()`, exposing a Windows drive prefix only after normalization) bypassed a `raw`-only drive-prefix check; updated `is_context_sensitive_path(raw, &entry.path)` in `documentation/frontmatter.rs` to check both `raw` and normalized `entry.path`, updated `docs/report.md`, and added unit + L1 coverage
        - strengthened R4-F3 tests in `lib/tests/l1/robustness.rs` to also cover normal `[dependencies]` conflicts, `target.'cfg(unix)'.{dev-dependencies,build-dependencies}` conflicts, and inherited `unresolved_path_dependency`
        - first native Windows cross-check (`just cross-check change-detection --os windows`, 470/470 passed) surfaced 3 multi-repo/multi-mode tests exceeding 5.0 s on Windows (`cargo_inherited_source_conflicts_and_omissions_use_workspace_field_and_span` 5.891 s, `cargo_inherited_controls_limits_and_member_overrides_keep_their_attribution` 8.444 s, `root_interpretation_drive_prefix_binds_platform_outcome_in_all_modes` 6.176 s); split those and the two ~3.7 s multi-mode tests into individual per-case `#[test]` functions so nextest parallelizes them across cores
        - re-ran all final gates: macOS `just test` (520/520, 0 ≥ 5.0 s), macOS `just lint` (clean for lib and CLI), `just check-tier-coverage change-detection` (0 stranded), native Windows `just cross-check change-detection --os windows` (485/485, 0 ≥ 5.0 s), `just -f change-detection/justfile publish-skills` (published `~/.claude/skills/use-change-detection/` with verified links and byte-identical schema), and end-to-end shipped CLI reproduction across R4-F1, R4-F2, and R4-F3
- work completed for independent audit and final verification gates at 19:03:00

### Completion Report

- outcome: **complete**; elapsed about 20 minutes (18:42:52 → 19:03:00)
- parent findings: **3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed**
- child rows: 25 instance/consumer rows (24 required + 1 discovered R4-F2.9): 17 fixed, 8 clean, 0 open
- open finding or child IDs: none
- no `human_review_items` needed: all three repairs follow the spec and review guidance while keeping schema version 1 and `ANALYZER_VERSION = 1` (unreleased crate, matching iterations 1–3)
- no deferred performance measurement: 0 tests reached 5.0 s on either macOS or native Windows
- verified repairs:
        - R4-F1 (R4-F1.1–R4-F1.7): extracted `changed_paths_by_side(&files)` excluding `FileKind::UnchangedOnDisk` and shared it across `documentation::match_documents`, `impact::declared_source_inputs`, and `impact::bind_test_input_facts`; updated `cli/src/render.rs::changes_line` to label `unchanged_on_disk` rows separately from changed files while preserving staging rows and metadata
        - R4-F2 (R4-F2.1–R4-F2.9): replaced `RootedDeclarations` with `PathInterpretations` (`(Side, raw, Option<target>)`) bound under `"path_interpretation"` in `comparison_id` for rooted, backslash-bearing, and raw-or-normalized drive-prefixed (`C:src/lib.rs`, `./C:src/lib.rs`) declarations; portable slash-separated relative entries keep an unbound cross-host identity; updated docs, schema, repo skill, and published `~/.claude/skills/use-change-detection/`
        - R4-F3 (R4-F3.1–R4-F3.9): introduced `SourceOrigin<'a>` in `cargo/deps.rs` to keep the workspace root's `Doc`, `DepDecl`, and `DepSpec` together when classifying inherited sources, split `decl_field` workspace segments into `["workspace", "dependencies", alias]`, and emitted actual locator keys (`"git"` / `"registry-index"`) instead of `"source"`, allowing duplicate inherited/definition diagnostics to collapse cleanly to the workspace manifest's field and span
- changed files:
        - core repairs (`75c6281ee` + follow-up): `change-detection/lib/src/lib.rs`, `change-detection/lib/src/documentation.rs`, `change-detection/lib/src/documentation/frontmatter.rs`, `change-detection/lib/src/documentation/tests.rs`, `change-detection/lib/src/capture.rs`, `change-detection/lib/src/capture/identity.rs`, `change-detection/lib/src/cargo/deps.rs`, `change-detection/cli/src/render.rs`
        - tests (`75c6281ee` + follow-up): `change-detection/lib/tests/l1/capture.rs`, `change-detection/lib/tests/l1/root_interpretation.rs`, `change-detection/lib/tests/l1/robustness.rs`, `change-detection/cli/tests/l1/cli.rs`, `change-detection/cli/tests/l1/loaders.rs`
        - docs and skills (`75c6281ee` + follow-up): `change-detection/docs/report.md`, `change-detection/docs/overview.md`, `change-detection/README.md`, `change-detection/docs/change-report-v1.schema.json`, `.claude/skills/change-detection/SKILL.md`, `~/.claude/skills/use-change-detection/` (republished)
- final verification:
        - `just -f change-detection/justfile test` (macOS, load avg 6.76): 520 tests run, 520 passed, 0 skipped, none at or above 5.0 s (verifies R4-F1–R4-F3 and all prior repairs)
        - `just -f change-detection/justfile lint` (macOS): clean for `change-detection` and `change-detection-cli`
        - `just check-tier-coverage change-detection`: 0 stranded tests
        - `just cross-check change-detection --os windows` (native Windows rig `build-win`, archive mode): 485 tests run, 485 passed, 0 skipped, none at or above 5.0 s (verifies R4-F1–R4-F3 including native Windows backslash, `C:src/lib.rs`, `./C:src/lib.rs`, and portable `./src/./lib.rs` identities)
        - `just -f change-detection/justfile publish-skills`: published `~/.claude/skills/use-change-detection/` with verified links, updated `report.md`, and byte-identical `change-report-v1.schema.json` (verifies R4-F2.8)
        - end-to-end CLI reproduction (`target/debug/change`, `repro_r4.sh`): verified R4-F1 worktree vs staged (`--json` and `--plain`), R4-F2 committed identities for `src\lib.rs`, `C:src/lib.rs`, `./C:src/lib.rs`, and `./src/./lib.rs`, and R4-F3 inherited source conflict (`--json` + `--plain` stderr) and Git/registry-index locator omissions


## Implementation of Review Findings #5

> **started at:** 2026-11-28T19:15:34-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-5.md'
- this is iteration 5 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- no blocked findings or open `human_in_the_loop` items exist in `review-5.md`; all four findings (R5-F1, R5-F2, R5-F3, R5-F4) are unblocked

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | A circular Rust module path prevents the report from finishing | fixed | every child R5-F1.1–R5-F1.6 verified fixed or clean; `cargo/targets.rs::walk` tracks active per-branch file ancestry (`Visit.ancestry`), cutting self and indirect cycles with located `module_path_unknown`; macOS `just test` 544/544 (0 ≥ 5.0 s), `just lint` clean, CLI probe passed |
| R5-F1.1 | Literal `#[path]` traversal (`common.rs` aliases itself): cut cycle, disclose incomplete module resolution, and finish | fixed | `cargo::tests::cargo_circular_module_paths_cut_the_cycle_and_keep_sibling_reuse`, `analysis::analysis_self_circular_module_path_finishes_and_preserves_independent_results`, and CLI probe confirm prompt completion, `module_path_unknown` on the cyclic side only, and preserved test change + module path |
| R5-F1.2 | Multi-file literal traversal (`common.rs` ↔ `support.rs`): detect indirect revisits of the same file in the active chain | fixed | `cargo::tests::cargo_circular_module_paths_cut_the_cycle_and_keep_sibling_reuse` and `analysis::analysis_multifile_circular_module_path_finishes_on_both_sides` assert termination on both sides, `module_path_unknown` on `src/support.rs`, and preserved `["common"]` path |
| R5-F1.3 | Target and side consumers: finish on both captured sides, preserving independent observations and established module paths | fixed | `analysis::analysis_self_circular_module_path_finishes_and_preserves_independent_results` asserts independent `src/lib.rs::indep` modification and established `["common"]` test path alongside new-side `module_path_unknown`; unit test confirms unreached `src/orphan.rs` gets `module_path: None` via `map.unknown` |
| R5-F1.4 | Legitimate module reuse (one target declares two names backed by same `common.rs` without revisit): keep both names | clean | `cargo::tests::cargo_circular_module_paths_cut_the_cycle_and_keep_sibling_reuse` and `analysis::analysis_sibling_module_reuse_keeps_both_module_identities` assert both `["first"]` and `["second"]` identities with zero `module_path_unknown` limits |
| R5-F1.5 | Conventional modules and unsupported attributes: preserve known and uncertain outcomes | clean | `cargo::tests::cargo_module_walk_from_target_roots`, `cargo::tests::cargo_unknown_module_paths_and_unreachable_files`, `analysis::analysis_mixed_roles_and_test_identities_by_module_and_target`, and `analysis::analysis_unreachable_test_has_unknown_target_and_module_path` pass |
| R5-F1.6 | Cargo membership, reverse effects, and other reference paths: preserve existing traversal and deduplication | clean | sibling loop sweep confirmed finite visited sets in `cargo/workspace.rs::assign`, `impact.rs::reverse_dependents`, and `source/facts.rs` containment guard; `cargo_dependency_edges_survive_cycles` and `analysis_reverse_graph_walks_cycles_once_with_deterministic_paths` pass |
| R5-F2 | Renames can hide analysis required by one of the two paths | fixed | every required child R5-F2.1–R5-F2.9 and discovered R5-F2.10 verified fixed or clean; per-side `classify_path` / `is_cargo_lock` routing in `lib.rs`, parse-before-equality in `config.rs` and `cargo/lock.rs`, docs and caller skill updated |
| R5-F2.1 | File pairing: keep proven `renamed` file row and both paths | clean | `rename_routing::rename_rust_test_to_and_from_disabled_reports_own_side_observations` and `rename_rust_test_staged_and_worktree_modes_preserve_rename_and_test_removal` assert one `FileKind::Renamed` row with both paths across commits, staged, and worktree modes |
| R5-F2.2 | Rust declaration, test, and file-local analysis (`tests/probe.rs` ↔ `tests/probe.rs.disabled`): use `.rs` path's own context, report removal/addition with limits and effects on that side | fixed | `rename_routing::rename_rust_test_to_and_from_disabled_reports_own_side_observations` verifies forward removal and reverse addition of both declarations, test change, `file_local` edge, `FileAnalysis::Rust`, no old-side `unsupported_format` on `.rs`, and no spurious old-side `target_unknown` on `.rs.disabled` |
| R5-F2.3 | Generic config routing (`settings.json` ↔ `settings.json.example`, YAML ↔ JSON): analyze supported paths in their own formats and validate newly named format without cross-format value diff | fixed | `rename_routing::rename_config_to_unsupported_and_across_formats_validates_each_side` verifies JSON ↔ `.example`, YAML-only → JSON (`malformed_document` + `structured_comparison_unavailable` on new JSON + YAML root removed), and valid JSON `.yml` → `.json` (per-format removal + addition, new-side `FileAnalysis::Json` precedence) |
| R5-F2.4 | Same-format equality shortcut (valid and duplicate-key JSON/TOML/YAML moved within same format): preserve valid no-change result and report duplicate-key error on malformed sides while reusing parse | fixed | `rename_routing::rename_same_format_reuses_parse_and_diagnoses_malformed_duplicates` proves via `analyze_recording_parses` that valid JSON gives 0 changes with 1 parse, and duplicate-key JSON/TOML/YAML renames each parse once while emitting `duplicate_key`, `structured_comparison_unavailable` on both sides, and `file_level` |
| R5-F2.5 | Cargo lockfile dispatch (`Cargo.lock` ↔ `Cargo.lock.saved`, `nested/Cargo.lock` control): report addition or removal when move enters or leaves lockfile domain | fixed | `rename_routing::rename_cargo_lock_leaving_entering_and_preserving_domain` verifies `Removed` leaving domain, `Added` entering domain, no spurious `unsupported_format` on `Cargo.lock`, and 0 lock changes for `Cargo.lock` → `nested/Cargo.lock` |
| R5-F2.6 | Cargo manifest discovery and generic TOML (`Cargo.toml` ↔ `Cargo.toml.saved`): preserve manifest handling and classify TOML by its own path | fixed | `rename_routing::rename_cargo_manifest_to_and_from_saved_preserves_manifest_and_toml_classification` verifies manifest dependency removal/addition alongside one-sided TOML root removal/addition and `FileAnalysis::Toml` |
| R5-F2.7 | Markdown file analysis and documentation candidates (`README.md` ↔ `README.md.disabled`): preserve candidate and describe Markdown side accurately without spurious unsupported-format limit | fixed | `rename_routing::rename_markdown_and_unsupported_paths_classify_each_side_independently` verifies `FileAnalysis::MarkdownFrontmatter`, preserved old-side `documentation_declared` candidate, and `unsupported_format` on `.disabled` only |
| R5-F2.8 | Unsupported source and config limits (`r.py` ↔ `r.txt`): classify Python path as unsupported language and text path as unsupported config on their own sides | fixed | `rename_routing::rename_markdown_and_unsupported_paths_classify_each_side_independently` verifies `unsupported_language` (`source`) on `r.py` and `unsupported_format` (`config`) on `r.txt` in both directions |
| R5-F2.9 | Display and independent path-driven effects: display corrected changes and limits in plain/text output and preserve effect selection on both paths | fixed | `cli/tests/l1/cli.rs::plain_staged_rust_rename_reports_removed_test_and_new_side_limit` and CLI probe verify plain output reports `2 declarations`, `1 test change`, and new-side `unsupported_format` only; `changed_paths_by_side` preserves path-driven effects on both paths |
| R5-F2.10 | Discovered sibling: malformed `Cargo.lock` renamed to `nested/Cargo.lock` with identical bytes bypassed lock validation | fixed | `cargo/lock.rs::compare_lockfile` validates both sides via `ParseCache` before applying equal-bytes shortcut; verified by `rename_routing::rename_malformed_cargo_lock_to_nested_reports_limits_on_both_sides` |
| R5-F3 | Rejected Cargo dependencies can establish membership or a dependency edge | fixed | the original R5-F3.1–R5-F3.8 cases pass. R5-F3.9 introduced a regression for member keys Cargo ignores; single `deps::internal_path_target` / `internal_target_of` decision shared by `workspace.rs::assign` and `deps.rs::Resolver` |
| R5-F3.1 | Direct automatic membership and dependency resolution (`git` beside internal `path`): keep valid side and leave bad side's automatic membership unestablished | fixed | `cargo_identity::cargo_identity_competing_git_beside_path_withholds_membership_and_edge` verifies both directions: clean side `member` + `path_internal` + `cargo_declared`, bad side `unestablished` + `unresolved` + no edge |
| R5-F3.2 | Rejected package name (`package = 123`), manifest facts, and reverse impact: rejected name cannot establish target, edge, or automatic membership; missing name still defaults to alias | fixed | `cargo_identity::cargo_identity_rejected_package_name_withholds_target_edge_and_membership` and CLI probe verify both directions withhold target, edge, and membership on `package = 123` while absent `package` defaults to alias |
| R5-F3.3 | Direct inheritance selector (`workspace = 123`, `workspace = false`): rejected selector cannot serve as a direct-path declaration | fixed | `cargo_identity::cargo_identity_rejected_workspace_selector_withholds_membership_and_edge` verifies both `workspace = 123` (build) and `workspace = false` (target build) withhold target, edge, and membership in both directions |
| R5-F3.4 | Conditioned dependency identity (`package = "other"`) and empty path validator (`path = ""`): resolve captured manifest's name before enrolling; keep empty-path rejection | fixed | `cargo_identity::cargo_identity_mismatched_package_and_empty_path_withhold_membership_and_edge` verifies both shapes in both directions |
| R5-F3.5 | Inherited definition's identity (`package = 123`, `workspace = 123`, competing `path`+`git`, package-name mismatch): use same identity checks for workspace definition and all consumers | fixed | `cargo_identity::cargo_identity_inherited_bad_definition_agrees_across_definition_consumer_and_membership` verifies all five bad workspace-definition shapes across normal, dev, build, and target tables: workspace definition, consumer, membership, and edges all agree |
| R5-F3.6 | Explicit membership, exclusion, and ordinary source controls: keep explicit membership and valid links to excluded/standalone packages; withhold invalid edge; external Git does not enroll | clean | `cargo_identity::cargo_identity_explicit_membership_excluded_and_git_controls` verifies explicit `members` keeps `member` beside `package = 123` with no edge, valid path to excluded keeps `excluded` + edge, and Git-only does not enroll |
| R5-F3.7 | Shared validator controls: retain field diagnostics and absence rules; distinguish outcomes when deciding internal target | clean | existing `robustness::cargo_rejected_scalar_fields_differ_from_absent_ones`, `manifest_regions::*`, and `cargo::tests::*` pass in full L1 run |
| R5-F3.8 | Unrelated rejected fields (`optional` malformed) and lockfile reader: keep independent path facts when rejected field does not identify target; preserve lockfile uncertainty | clean | `cargo_identity::cargo_identity_unrelated_rejected_optional_keeps_path_membership_and_edge` verifies `optional = "yes"` keeps `member` + `cargo_declared` edge with `conditional.optional == None`; existing `robustness::lock_decision_*` tests pass |
| R5-F3.9 | Member-side `path`, `git`, or `package` beside `workspace = true` | regression | `member_conflicts_with_inherited_target` withholds the link, automatic membership, and reverse effect. Cargo ignores these member keys and retains the workspace declaration’s path. See R6-F2 in review 6. |
| R5-F4 | Cargo dependency diagnostics can point away from the written field | partially fixed | the original R5-F4.1–R5-F4.7 cases pass. R5-F4.8 still misses member diagnostics with an absent or malformed workspace definition; authored key spellings and value spans carried from `manifest.rs` through `cargo.rs` and `deps.rs` |
| R5-F4.1 | Inherited default-feature semantic check (edition 2024 `default_features = false`, normal and target-conditioned): use `default_features` and value span on rejecting side | fixed | `robustness::cargo_multiline_inherited_default_features_uses_authored_key_and_value_span` verifies line 7 col 20 on both new and old sides (normal and target-conditioned) with key `default_features` |
| R5-F4.2 | Direct and inherited default-feature checks with actual key spellings: keep right key and duplicate behavior; use rejected value span for semantic diagnostics | fixed | same test verifies direct `default_features = false` (line 10 col 20), inherited `default-features = false` (line 13 col 20), and both spellings together (`default-features` semantic at line 16 col 20 + `DuplicateKey` on `default_features` at line 17 col 20) |
| R5-F4.3 | Shared boolean and alias shape checks: preserve omitted, accepted, malformed, and duplicate distinctions | clean | same test verifies omitted control, edition-2021 `default_features = false` (zero diagnostics), wrong-type `"false"` (`default_features` at line 20 col 20), and duplicate key at line 17 col 20 |
| R5-F4.4 | Other named semantic dependency fields (inherited `version` override, direct `workspace = false`, workspace `optional = true`): preserve owning manifest and use named value's span | fixed | `robustness::cargo_multiline_semantic_dependency_fields_use_value_spans` verifies `Cargo.toml:(5, 12)` (`optional`), `member/Cargo.toml:(7, 11)` (`version`), and `member/Cargo.toml:(10, 13)` (`workspace`); updated R4-F3 inline span tests also assert exact value columns `(5, 58)` and `(16, 37)` |
| R5-F4.5 | Legacy dependency table spelling check (edition 2024 `[dev_dependencies]` / build / target-conditioned): attribute diagnostic to authored table and its location | fixed | `robustness::cargo_edition_2024_legacy_dependency_table_diagnoses_table_once` verifies one diagnostic per legacy table (`dev_dependencies`, `build_dependencies`, and target-conditioned variants) at table headers regardless of child count; updated `cargo_exception_spelling_is_validated_before_defaults` |
| R5-F4.6 | Source conflicts, locator omissions, and consumer-specific limits: preserve repaired source locations and declaration-level limits | clean | `cargo_edition_2024_legacy_dependency_table_diagnoses_table_once` verifies source conflict (`(11, 14)`) and locator omission (`(9, 41)`) inside legacy tables; all R4-F3 and lockfile tests pass |
| R5-F4.7 | Human and machine projection (`--json` and `--plain`): both receive corrected library location | fixed | `cli/tests/l1/loaders.rs::loaders_cargo_multiline_inherited_default_features_locates_value_in_json_and_plain` and CLI probe verify JSON (`field: ["dependencies", "pkg", "default_features"]`, line 7 col 20) and `--plain` stderr (`member/Cargo.toml:7:20`, no line 5 header) |
| R5-F4.8 | Discovered sibling: edition-2024 inherited `default_features = true` (or `false` under workspace `default-features = false`) was undiagnosed, and `Got::Invalid` inherited overrides emitted a duplicate header diagnostic | partially fixed | `deps.rs::inherited` locates the member’s edition-2024 legacy boolean when the workspace definition resolves and its default-feature value has a valid or absent shape. A missing definition or rejected workspace default-feature value suppresses that member diagnostic. Shape-rejected overrides emit one diagnostic at their own value span. |

### Progress
- starting the work on 'R5-F1: A circular Rust module path prevents the report from finishing' at 19:16:40
        - defect class: using an identity that grows at every step to detect a cycle in a finite set of captured files
        - sibling sweep across `change-detection/lib/src/` checked every loop and queue (`cargo/targets.rs::walk`, `cargo/workspace.rs::assign`, `cargo/workspace.rs::designate`, `impact.rs::reverse_dependents`, `source/facts.rs` containment walk, `config.rs::diff`, `documentation.rs::match_documents`); only `cargo/targets.rs::walk` used a growing `(file, module_path)` key without an active-ancestry guard
        - completed: `cargo/targets.rs::walk` now tracks the active file ancestry (`BTreeSet<Vec<u8>>`) per queued branch and cuts any `#[path]` or conventional module edge that revisits a file already in its ancestry, emitting a located `LimitCode::ModulePathUnknown` (`Analysis::Cargo`) on the declaring file and marking the target's unknown set while keeping independent sibling reuse of one file across multiple module names
        - added tests: `cargo::tests::cargo_circular_module_paths_cut_the_cycle_and_keep_sibling_reuse` and L1 tests `analysis::analysis_self_circular_module_path_finishes_and_preserves_independent_results`, `analysis::analysis_multifile_circular_module_path_finishes_on_both_sides`, `analysis::analysis_sibling_module_reuse_keeps_both_module_identities`
        - focused verification: `cargo nextest run -p change-detection -E 'test(circular_module) | test(sibling_module_reuse) | test(cargo_module_walk) | test(cargo_unknown_module) | test(analysis_mixed_roles) | test(analysis_unreachable_test)'` — 8/8 passed in 0.397 s (max 0.241 s)
- work completed for 'R5-F1: A circular Rust module path prevents the report from finishing' at 19:21:15
- starting the work on 'R5-F2: Renames can hide analysis required by one of the two paths' at 19:21:16
        - defect class: using the destination's filename or identical bytes as proof that both sides belong to the same analysis domain
        - sibling sweep across `change-detection/lib/src/` audited `lib.rs::assemble` (`file.any_path()` routing), `config.rs::compare_file` (`old_bytes == new_bytes` pre-parse shortcut), `cargo/lock.rs::compare_lockfile` (`a == b` pre-parse shortcut), `capture/snapshot.rs::analysis_input`, `documentation.rs::match_documents`, and `source/compare.rs`; found routing and equality-shortcut defects in `lib.rs`, `config.rs`, and `cargo/lock.rs`
        - completed: `lib.rs::assemble` now classifies each side's path independently via `classify_path` (`Rust`, `Config(format)`, `Markdown`, `UnsupportedLanguage`, `UnsupportedFormat`) and pairs endpoints only within a shared domain, running one-sided analysis when a rename crosses domains; `Cargo.lock` is dispatched per side via `is_cargo_lock`
        - decision: when both endpoints succeed in different detailed analyzers (for example valid JSON bytes moved from `.yml` to `.json`), `file.analysis` uses the new side's detailed analyzer, falling back to the old side's detailed analyzer when the new side is unsupported or malformed, and `file_level` when neither ran (no wire schema change; documented in `docs/report.md`)
        - completed: `config::compare_file` now returns `ConfigComparison { changes, analyzed }` and always parses through `ParseCache` before applying the equal-bytes shortcut (reusing one parse per `(format, digest)` so malformed same-format renames report diagnostics and limits on both sides); `cargo/lock.rs::compare_lockfile` validates both sides through `ParseCache` before applying its equal-bytes shortcut
        - added tests: `lib/tests/l1/rename_routing.rs` (7 L1 tests covering R5-F2.1–R5-F2.9, including parse-count proof via `analyze_recording_parses` and malformed `Cargo.lock` rename) and `cli/tests/l1/cli.rs::plain_staged_rust_rename_reports_removed_test_and_new_side_limit`
        - focused verification: `cargo nextest run -p change-detection -p change-detection-cli -E 'test(rename_routing) | test(plain_staged_rust_rename) | test(config::tests) | test(parse_sharing)'` — 33/33 passed in 1.637 s (max lib 0.573 s, CLI 1.194 s)
- work completed for 'R5-F2: Renames can hide analysis required by one of the two paths' at 19:27:10
- starting the work on 'R5-F3: Rejected Cargo dependencies can establish membership or a dependency edge' at 19:27:11
        - defect class: treating a rejected or mismatched identity field as sufficient evidence to name a target in a downstream decision
        - sibling sweep across `change-detection/lib/src/cargo/` audited `deps.rs` (`expected_package` fallback on `Got::Invalid`, `workspace = false` fall-through in `resolve`, unchecked `definition.workspace` in `inherited`), `workspace.rs` (`declared_path` ignoring `workspace`, competing `git`, invalid source fields, `package`, and target manifest name), and `cargo.rs` (`dependency_edges`); lockfile identity handling in `cargo/lock.rs` already withholds pairing/absence on invalid `name`/`version`/`source`
        - completed: unified internal path-target identification into `deps::internal_path_target` / `deps::internal_target_of` (using `expected_package_name`, which defaults absent `package` to alias but returns `None` for rejected `Got::Invalid`); both `workspace.rs::assign` (replacing `declared_path`) and `deps.rs::Resolver` (`resolve`, `inherited`, `source`) now share this single decision, withholding automatic membership, `path_internal`, and reverse edges whenever `workspace` (`false`/wrong-type/on workspace definition), source fields (`path`+`git`/invalid), or `package` (wrong-type/mismatched) is rejected, while keeping explicit membership, excluded/standalone valid links, and unrelated rejected fields (`optional`) intact
        - added tests: `lib/tests/l1/cargo_identity.rs` (7 L1 tests covering R5-F3.1–R5-F3.8 in both directions across normal, dev, build, target-conditioned, and inherited tables)
        - focused verification: `cargo nextest run -p change-detection -E 'test(cargo_identity) | test(cargo::tests) | test(cargo_rejected) | test(cargo_inherited) | test(rename_malformed_cargo_lock)'` — 40/40 passed in 1.215 s (max 1.010 s)
- work completed for 'R5-F3: Rejected Cargo dependencies can establish membership or a dependency edge' at 19:31:50
- starting the work on 'R5-F4: Cargo dependency diagnostics can point away from the written field' at 19:31:51
        - defect class: losing the authored spelling or value span when a parsed dependency field reaches semantic validation
        - the diagnostics repaired in this cycle were in `deps.rs` (hardcoded `"default-features"` and declaration header `at` on inherited default-feature check, missing edition-2024 check for inherited `default_features = true`, header `at` on direct `default_features`, workspace `optional`, direct `workspace = false`, inherited forbidden overrides, and per-child diagnostics for edition-2024 legacy underscore dependency tables)
        - completed: `manifest.rs` now records `optional_at`, `default_features_at`, and `workspace_at` value spans on `DepSpec` and valid legacy underscore tables (`LegacyTable { field, at }`) on `Declarations`
        - completed: `cargo.rs` emits one `InvalidField` diagnostic per edition-2024 legacy underscore dependency table at the table header (`["dev_dependencies"]`, `["build_dependencies"]`, `["target", ..., "dev_dependencies"|"build_dependencies"]`) instead of one per child declaration
        - completed: `deps.rs` now emits the authored `default_features` / `default-features` key and value span for direct and inherited edition-2024 checks (including inherited `default_features = true` when the workspace definition resolves and its default-feature shape is valid or absent), uses value spans on workspace `optional`, direct `workspace = false`, and shape-valid member keys ignored by inheritance (avoiding duplicate header diagnostics when shape validation already diagnosed a `Got::Invalid` override)
        - added and updated tests: updated expected value columns in `robustness::cargo_workspace_definition_forbidden_optional_uses_separate_segments` and `robustness::cargo_inherited_member_override_keeps_member_attribution`; added `robustness::cargo_multiline_inherited_default_features_uses_authored_key_and_value_span`, `robustness::cargo_multiline_semantic_dependency_fields_use_value_spans`, `robustness::cargo_edition_2024_legacy_dependency_table_diagnoses_table_once`, and `cli/tests/l1/loaders.rs::loaders_cargo_multiline_inherited_default_features_locates_value_in_json_and_plain`
        - focused verification: `cargo nextest run -p change-detection -p change-detection-cli -E 'test(cargo_multiline) | test(cargo_edition_2024_legacy) | test(cargo_workspace_definition_forbidden) | test(cargo_inherited) | test(loaders_cargo_multiline) | test(loaders_cargo_inherited)'` — 13/13 passed in 1.563 s (max lib 0.583 s, CLI 1.140 s)
- work completed for 'R5-F4: Cargo dependency diagnostics can point away from the written field' at 19:36:45
- starting final verification gates at 19:36:46
        - first full L1 suite surfaced one legacy test (`robustness::cargo_exception_spelling_is_validated_before_defaults`) asserting the old per-child `["dev_dependencies", "x"]` diagnostic superseded by R5-F4.5; updated to assert `["dev_dependencies"]`
        - `just -f change-detection/justfile lint` flagged `clippy::type_complexity` on `cargo/targets.rs::walk`'s queue tuple; extracted named `struct Visit` and re-ran full lint and L1 suite
        - republished `~/.claude/skills/use-change-detection/` via `just -f change-detection/justfile publish-skills`, verified byte-identical JSON schema and updated `report.md`
        - ran end-to-end shipped CLI probes against `target/debug/change` for all four findings (R5-F1 circular module, R5-F2 staged Rust rename, R5-F3 rejected `package = 123`, R5-F4 multiline `default_features = false`): all 4 passed
- work completed for final verification gates at 19:44:35

### Completion Report

- outcome: **complete**; elapsed about 29 minutes (19:15:34 → 19:44:35)
- the implementer recorded all four parent findings as fixed. Review 6 verified three original repairs and found R5-F4 partially fixed.
- the repair ledger contains 33 instance/consumer rows (30 from review 5 plus R5-F2.10, R5-F3.9 and R5-F4.8). The dated correction below records the observed exceptions.
- the completion report recorded no open child IDs at the end of the repair. Review 6 found remaining work on R5-F4.8 and a regression from R5-F3.9.
- no `human_review_items` were recorded. The `file.analysis` cross-domain precedence (new side over old side) keeps schema version 1 and `ANALYZER_VERSION = 1` (unreleased crate, matching iterations 1–4).
- no deferred performance measurement: 0 of 544 tests reached 5.0 s
- cross-OS: all four repairs are in-memory byte-path, TOML-span, and module-ancestry logic with no `#[cfg]`, filesystem, or native-`Path` changes; hosted CI remains the cross-OS proof
- verified repairs:
        - R5-F1 (R5-F1.1–R5-F1.6): `cargo/targets.rs::walk` tracks active per-branch file ancestry (`Visit.ancestry`), cutting direct and indirect cycles with a located `module_path_unknown` limit while preserving established module paths, sibling file reuse, and independent results
        - R5-F2 (R5-F2.1–R5-F2.10): `lib.rs::assemble` classifies each side of a renamed file by its own path (`classify_path`, `is_cargo_lock`), pairing only within a shared domain and running one-sided analysis across domains with documented new-side-first `file.analysis` precedence; `config.rs::compare_file` and `cargo/lock.rs::compare_lockfile` parse through `ParseCache` before applying equal-bytes shortcuts so malformed same-format renames report diagnostics and limits while parsing once
        - R5-F3 (R5-F3.1–R5-F3.9): unified internal path-target identification into `deps::internal_path_target` / `internal_target_of` shared by `workspace.rs::assign` and `deps.rs::Resolver`, withholding automatic membership, `path_internal`, and reverse edges whenever `workspace`, source fields, or `package` is rejected or mismatched while keeping explicit membership, excluded links, and unrelated rejected fields intact
        - R5-F4 (R5-F4.1–R5-F4.7 and part of R5-F4.8): `manifest.rs` carries value spans (`optional_at`, `default_features_at`, `workspace_at`) and valid legacy underscore tables (`LegacyTable`), `cargo.rs` emits one edition-2024 diagnostic per legacy table at its header, and `deps.rs` emits authored keys (`default_features` vs `default-features`) and value spans for the manifest diagnostics exercised by the original cases
- changed files (this cycle):
        - core repairs: `change-detection/lib/src/cargo/targets.rs` (R5-F1); `change-detection/lib/src/lib.rs`, `change-detection/lib/src/config.rs`, `change-detection/lib/src/config/tests.rs`, `change-detection/lib/src/cargo/lock.rs` (R5-F2); `change-detection/lib/src/cargo/workspace.rs`, `change-detection/lib/src/cargo/deps.rs` (R5-F3, R5-F4); `change-detection/lib/src/cargo/manifest.rs`, `change-detection/lib/src/cargo.rs` (R5-F4)
        - tests: `change-detection/lib/src/cargo/tests.rs`, `change-detection/lib/tests/l1/analysis.rs` (R5-F1); `change-detection/lib/tests/l1/rename_routing.rs` (new), `change-detection/cli/tests/l1/cli.rs` (R5-F2); `change-detection/lib/tests/l1/cargo_identity.rs` (new) (R5-F3); `change-detection/lib/tests/l1/robustness.rs`, `change-detection/cli/tests/l1/loaders.rs` (R5-F4); `change-detection/lib/tests/l1/main.rs`
        - docs and skills: `change-detection/docs/report.md`, `change-detection/docs/change-report-v1.schema.json`, `.claude/skills/change-detection/SKILL.md`, `~/.claude/skills/use-change-detection/` (republished)
- final verification:
        - `just -f change-detection/justfile test` (macOS, load avg 4.30): 544 tests run, 544 passed, 0 skipped, none at or above 5.0 s (nextest 11.728 s; verifies R5-F1–R5-F4 and all prior repairs)
        - `just -f change-detection/justfile lint` (macOS): clean for `change-detection` and `change-detection-cli`
        - `just check-tier-coverage change-detection`: 0 stranded tests
        - `just -f change-detection/justfile publish-skills`: published `~/.claude/skills/use-change-detection/` with verified links, updated `report.md`, and byte-identical `change-report-v1.schema.json`
        - end-to-end shipped CLI probes (`target/debug/change`): verified R5-F1 circular module completion, R5-F2 staged Rust rename plain output, R5-F3 rejected `package = 123` membership/edges, and R5-F4 multiline `default_features = false` JSON + plain stderr location

### Record corrections, 2026-11-28 (review 6)

- The repair ledger described member-side `path`, `git`, and `package`
  beside `workspace = true` as identity overrides. On disposable fixtures,
  `cargo metadata --offline --no-deps --format-version 1` accepted both
  string and integer forms of those keys and reported the workspace
  definition’s local dependency path. The shipped `change repo --staged
  --json` reported the link only on the side without a member key. R6-F2
  records that regression.
- The ledger said any valid legacy `default_features` boolean in an
  edition-2024 member was diagnosed. The shipped CLI located it when the
  definition and its default-feature flag were usable. With the definition
  absent or its flag malformed, the CLI omitted the member’s authored
  value at line 8, column 20. That part of R5-F4.8 remains open.
- The repair addressed manifest value spans. In a multiline lockfile probe,
  both JSON and plain stderr pointed to the row header on line 3.
  The rejected `source` value was on line 6. R6-F5 records this separate
  reader defect.

## Implementation of Review Findings #6

> **started at:** 2026-11-28T22:13:35-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-6.md'
- this is iteration 6 of the review-to-implement cycle
- the review's `implemented` flag was verified false before repairs. The review lists no human rulings or blocked findings.
- rejected input produces a located diagnostic when available and a limit for unestablished facts. Valid independent observations survive. Omitted auto flags use Cargo defaults, valid empty target arrays permit automatic discovery, and omitted lockfile source identifies a local package. A missing required lockfile field uses the record location.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R6-F1 | Rejected edition-2024 dependency tables must not establish internal links | fixed | Shared edition eligibility governs workspace traversal and dependency publication. Ten new public cases and the existing unreadable-region and diagnostic controls passed. |
| R6-F1.1 | Root legacy dev table is located and rejected | fixed | `legacy_dependency_table_root_dev_withholds_membership_comparison_and_effect` asserts both directions and the table diagnostic and limit at 7:2. |
| R6-F1.2 | Root legacy build table is located and rejected | fixed | `legacy_dependency_table_root_build_withholds_membership_comparison_and_effect` asserts both directions and the table diagnostic and limit at 7:2. |
| R6-F1.3 | Target-conditioned legacy dev table is located and rejected | fixed | `legacy_dependency_table_target_dev_withholds_membership_comparison_and_effect` asserts both directions, the location at 7:21 and the surviving edge condition. |
| R6-F1.4 | Target-conditioned legacy build table with inherited edition and dependency is located and rejected | fixed | `legacy_dependency_table_target_build_uses_inherited_edition_and_dependency` asserts both directions, the location at 7:21, and preservation of the workspace definition and surviving conditioned edge. |
| R6-F1.5 | Automatic membership withholds the sole rejected link, preserving independently proven membership | fixed | The four spelling tests withhold only the rejected side’s implicit membership. `legacy_dependency_table_rejection_keeps_an_independently_listed_member` retains explicit membership while withholding its rejected edge. |
| R6-F1.6 | Dependency comparison retains region uncertainty and old link while reverse effects exclude the rejected side | fixed | All four spelling tests assert one valid sibling modification, no fabricated addition or removal, a side-local unreadable-region limit, and exactly the accepted-side reverse effect. |
| R6-F1.7 | Canonical/edition-2021 legacy tables keep links, wrong-type tables retain uncertainty, normal and workspace tables keep canonical handling | clean | `cargo_exception_spelling_is_validated_before_defaults` verifies edition 2021. The spelling regressions retain canonical links, the normal dependency change and the workspace definition. `manifest_regions` covers wrong shapes for normal, dev, build, conditioned, and workspace tables in both directions. |
| R6-F1.8 | Empty or shadowed legacy table diagnoses the rejected spelling in edition 2024 and keeps canonical identities | fixed | `legacy_dependency_table_empty_and_shadowed_spelling_keeps_canonical_and_explicit_membership` checks both legacy diagnostic fields and locations with no false changes and both canonical reverse effects. Canonical precedence preserves the sound facts beside the extra spelling. |
| R6-F1.9 | Edition-only edit and invalid or missing inherited edition do not establish legacy links. Canonical and edition-2015 default controls stay usable | fixed | `legacy_dependency_table_edition_only_edit_uses_known_and_default_editions` establishes the omitted-edition control. Three inherited-edition regressions compare known 2021 with missing, wrong-type, and unknown edition and assert membership, edge, comparison, and located-limit outcomes. |
| R6-F2 | Ignored member fields must preserve inherited Cargo paths and package names | fixed | Both consumers use the selected workspace definition. The 21 new public regressions and the existing direct, definition, selector, and diagnostic controls passed. |
| R6-F2.1 | Ignored member path, valid string and wrong type | fixed | `cargo_identity_ignored_member_path` and `_path_invalid` retain the exact internal manifest and package, and locate the member path diagnostic at its value. |
| R6-F2.2 | Ignored member Git source, valid string and wrong type | fixed | `cargo_identity_ignored_member_git` and `_git_invalid` keep the workspace local source and locate the written Git value's diagnostic. |
| R6-F2.3 | Ignored member package name, valid string and wrong type | fixed | `cargo_identity_ignored_member_package` and `_package_invalid` verify that alias `alias` still resolves package `core` and locate each ignored package value. |
| R6-F2.4 | Ignored registry, registry-index and version preserve dependency identity | clean | Six `cargo_identity_ignored_member_registry*` and `cargo_identity_ignored_member_version*` cases verify string and wrong-type shapes, both inherited identities and the exact member diagnostic. |
| R6-F2.5 | Automatic membership and reverse effects preserve inherited links on both sides | fixed | Each path, Git and package shape test verifies implicit `core` membership on both sides and exactly one reverse Cargo effect per side, with `app` the sole explicit member. |
| R6-F2.6 | Direct and workspace source conflicts, rejected package name or selector stay unusable | clean | `cargo_identity_competing_git_beside_path_withholds_membership_and_edge`, `cargo_identity_rejected_package_name_withholds_target_edge_and_membership`, `cargo_identity_rejected_workspace_selector_withholds_membership_and_edge` and `cargo_identity_inherited_bad_definition_agrees_across_definition_consumer_and_membership` exclude bad sides and retain good sides. |
| R6-F2.7 | Manifest comparison ignores consumer source, package and requirement keys while a real member override retains the inherited facts | fixed | The 18 one-field cases yield zero effective dependency changes. Adding one real optional override then produces exactly one `modified` record with only `optional` changed and the expected workspace requirement, source, name, and internal target on both sides. |
| R6-F2.8 | An ignored key must also preserve a workspace Git or registry source and its effective identity | fixed | The staged baseline CLI reproduced unresolved results for inherited Git and registry. `cargo_identity_ignored_member_path_keeps_inherited_git_source` and `_registry_source` now verify both effective classes and locators with no fabricated internal target, membership, source modification, or edge. |
| R6-F2.9 | Git branch, tag and rev fields on the member do not change inherited source identity. Wrong shapes still get their own diagnostics | clean | Six branch/tag/rev cases preserve the inherited local identity for both field shapes and verify shape diagnostics at the written value. `cargo_identity_ignored_member_refs_keep_inherited_git_identity` verifies an inherited Git definition keeps its identity even with competing written member references. |
| R6-F3 | Rejected Cargo target settings must withhold affected automatic test identities | fixed | Validated auto flags, declaration eligibility, and edition defaults now govern conventional candidates. The focused Level 1 suite passed 73 tests, including the public matrix, existing target/module controls, and JSON/plain projection. |
| R6-F3.1 | Wrong-type and empty-string flags for lib, bin, example, test and bench | fixed | The five `target_discovery::auto*` modules assert the exact manifest field diagnostic, side-local target limits, and empty target identities for both string shapes. `malformed_autobins_withholds_package_and_filename_defaults` checks both binary root conventions. |
| R6-F3.2 | Omitted, true and false auto flag controls | clean | The same five modules verify omitted, true, and false flags against known roots. Omitted and true supply the exact target and empty root module path. False supplies no named candidate or manifest uncertainty. TOML has no null boolean. |
| R6-F3.3 | Invalid lib table, wrong-type and all-invalid target lists, and valid empty arrays | fixed | `malformed_library_table_withholds_default_library` and the four target-list modules check wrong whole fields, all-invalid arrays, and valid empty arrays. Rejected shapes keep the diagnostic and withhold names. Empty arrays retain the exact default kind and name. |
| R6-F3.4 | Mixed lists and rejected explicit identity fields preserve explicit siblings and withhold affected conventional identities | fixed | The four mixed-array tests retain the independently established explicit target. Explicit name/path rejection tests cover library and test declarations. Known names and paths withhold affected conventional targets while unrelated conventional and explicit targets survive. With neither identity field established, all conventional candidates of the kind remain unknown. |
| R6-F3.5 | Edition-2015 and edition-2021 controls and rejected editions carry edition-dependent uncertainty | fixed | Six `target_discovery` edition checks distinguish 2015 and 2021 from unknown spelling and wrong type, and retain explicit flags and edition-independent defaults. Staged CLI probes also cover inherited 2015, 2021, absent, unknown-spelling, and wrong-type workspace editions, preserving explicit targets and both target and inheritance limits where applicable. |
| R6-F3.6 | Explicit targets, invalid build-script fallback control, target limit and CLI/test-candidate projection | fixed | `malformed_auto_flag_preserves_explicit_target` and `loaders_cargo_target_discovery_reports_rejected_candidate_in_json_and_plain` preserve the explicit root module, leave the affected source candidate unknown, and show its side-local limit. Plain output locates the manifest value at 5:13. `invalid_build_setting_does_not_fall_back_to_build_rs` verifies the existing build-script control. The R6-F4 modified-body control also proves the surviving old known target and the new unknown candidate have side-local paths. |
| R6-F3.7 | A reserved name with an absent captured explicit root, or a nameless declaration with a known path, cannot become a same-name or same-path conventional target | fixed | `absent_captured_explicit_root_does_not_restore_the_convention` and `omitted_name_does_not_default_for_tests` verify that the affected conventional identity stays unknown and an unrelated target still resolves. Baseline CLI probes reproduced both false names. |
| R6-F3.8 | Duplicate target names and ambiguous implicit roots withhold only the conflicting identities. Distinct explicit names can share one root | fixed | Public tests for competing conventional roots, competing implicit explicit roots, and duplicate explicit names establish no name for the affected roots. The distinct-name shared-root test keeps both explicit aliases and an independent automatic target. Offline Cargo and baseline CLI probes establish the expected identity boundary. |
| R6-F3.9 | Affected roots retain file-level target uncertainty even when another kind establishes a target on the same file | fixed | `rejected_kind_reports_uncertainty_beside_a_known_target_on_the_same_root` preserves the exact test alias and reports its independent target uncertainty. `missing_target_and_module_path_both_remain_visible` confirms both limits also coexist on a non-test file. |
| R6-F3.10 | Required-feature shapes are diagnosed independently of a known target name and root | clean | `required_features_rejection_does_not_change_the_source_identity` locates the invalid array element and keeps both independently named explicit targets. Target existence and root identity do not assert that a feature-gated target will execute. |
| R6-F3.11 | A rejected package name withholds defaults derived from that name and preserves independently named binary roots | clean | `rejected_package_name_only_withholds_names_that_depend_on_it` checks the located package-name rejection, no default library or primary binary name, and the exact independent filename-derived binary. |
| R6-F4 | Compare Rust test identities in their own side-local context | fixed | The analyzer compares captured test placements before grouping them by change and module. All 11 children are verified. |
| R6-F4.1 | Exact conventional integration target rename exposes both identities | fixed | `exact_conventional_rename_keeps_the_declaration_and_changes_the_test_identity` proves exactly the old `probe` and new `smoke` with their own paths. The equal-byte source is extracted once in the recorded run, whose result equals ordinary analysis. |
| R6-F4.2 | Renamed module exposes both identities | fixed | `exact_module_rename_combines_file_and_inline_module_names` proves the exact rename changes the module path from `probe::nested` to `smoke::nested`, preserving the library target. |
| R6-F4.3 | Changed target/package identity and body expose side-specific records through output | fixed | `edited_test_with_renamed_explicit_target_has_one_record_per_side`, `edited_test_with_renamed_package_has_one_record_per_side`, and `changing_target_kind_changes_identity_even_with_a_stable_name` assert both side-local records. CLI JSON compares complete records, and plain output counts one edited declaration and two test changes. |
| R6-F4.4 | Stable explicit target or module-alias moves and stable body edit controls | clean | `exact_move_preserves_explicit_target_name` and `exact_move_preserves_literal_module_alias` prove zero test changes. `body_edit_preserves_identity_and_paths` proves exactly one modified record with both paths. |
| R6-F4.5 | Removed test attribute, cross-domain rename and unknown-context controls | clean | `attribute_removal_reports_only_the_removed_candidate`, the staged/worktree and commit `rename_rust` controls, and `analysis_unreachable_test_has_unknown_target_and_module_path` preserve one-sided declarations and explicitly unknown context. Rust byte capture and UTF-8 failures still stop paired source analysis before attribution. |
| R6-F4.6 | Compare individual targets before grouping so a stable shared target stays paired beside a target rename | fixed | `edited_shared_test_pairs_stable_target_beside_the_renamed_one` proves the shared library occurs once with both paths, and only the changed integration target gets added and removed records. |
| R6-F4.7 | A same-named package in a different manifest owns a distinct identity even for an exact test move | fixed | `exact_move_between_same_named_packages_changes_ownership` proves two owning manifests establish distinct placements even when the package and target names agree. The existing one-sided source paths identify both records. |
| R6-F4.8 | A rejected target or unresolved module on one side cannot establish absence. Keep modified evidence on the side that establishes it | fixed | `edited_test_beside_rejected_autotests_preserves_each_sides_evidence`, `edited_test_with_new_unresolved_module_keeps_the_old_known_path`, and `rejected_package_name_does_not_erase_the_known_side` prove incomplete contexts retain available evidence with one path per record and no inferred removals or additions. |
| R6-F4.9 | Context-only test changes reach report counts without turning an unchanged declaration into a changed declaration or effect origin | fixed | Exact-rename library and CLI tests assert the declaration is unchanged, no relationships are invented, and plain output counts two test changes. `a_manifest_edit_does_not_select_unmodified_test_files` verifies the pipeline remains scoped to selected Rust files. Existing mixed-role and file-local relationship checks passed. |
| R6-F4.10 | Scoped incompleteness preserves facts for independent targets and known absence where discovery is complete | fixed | The disabled auto control establishes the old identity is absent. The rejected kind, named explicit path, unreadable target list, and suppressed root tests check the appropriate unresolved scope. Independent target renames and stable shared placements still compare. |
| R6-F4.11 | Incomplete module walks keep a location when an independently known target would hide fallback context | fixed | `unplaced_library_module_does_not_break_a_stable_integration_identity` and `unreadable_library_root_locates_module_uncertainty_beside_a_stable_target` prove the Cargo module limit is located even with an independent placement. The existing Cargo walker controls also pass. |
| R5-F4 | Finish locating the inherited member's authored legacy dependency field | fixed | Authored member and workspace keys are validated at their known value spans before unresolved inheritance or invalid defaults can suppress them. All 12 child rows verified. |
| R5-F4.1 | Inherited default-feature semantic check (edition 2024 `default_features = false`, normal and target-conditioned): use `default_features` and value span on rejecting side | already fixed | `cargo_multiline_inherited_default_features_uses_authored_key_and_value_span` checks both directions at 7:20, with the authored underscore key for normal and target-conditioned dependencies. |
| R5-F4.2 | Direct and inherited default-feature checks with actual key spellings: keep right key and duplicate behavior; use rejected value span for semantic diagnostics | already fixed | The same multiline test checks the direct underscore and inherited hyphen spans at 10:20 and 13:20, and the canonical semantic and duplicate alias spans at 16:20 and 17:20. |
| R5-F4.3 | Shared boolean and alias shape checks: preserve omitted, accepted, malformed, and duplicate distinctions | clean | The multiline test checks omission, edition 2021 acceptance, one wrong-type underscore diagnostic at 20:20, and exactly one duplicate-key diagnostic with both spellings. |
| R5-F4.4 | Other named semantic dependency fields (inherited `version` override, direct `workspace = false`, workspace `optional = true`): preserve owning manifest and use named value's span | already fixed | `cargo_multiline_semantic_dependency_fields_use_value_spans` verifies root optional at 5:12, member version at 7:11, and member workspace selector at 10:13. `cargo_inherited_member_override_keeps_member_attribution` verifies the inline member value. |
| R5-F4.5 | Legacy dependency table spelling check (edition 2024 `[dev_dependencies]` / build / target-conditioned): attribute diagnostic to authored table and its location | already fixed | `cargo_edition_2024_legacy_dependency_table_diagnoses_table_once` asserts one diagnosis at each of the four authored legacy table headers. |
| R5-F4.6 | Source conflicts, locator omissions, and consumer-specific limits: preserve repaired source locations and declaration-level limits | clean | The legacy-table, inherited source conflict and locator, inherited path limit, and `lock_record_invalid_locator` controls passed. They verify source field identity, member versus workspace evidence, and the lock locator key and index. Its value span is tracked by R6-F5. |
| R5-F4.7 | Human and machine projection (`--json` and `--plain`): both receive corrected library location | already fixed | `loaders_cargo_multiline_inherited_default_features_locates_value_in_json_and_plain` checks the exact member key and 7:20 in JSON and plain stderr. |
| R5-F4.8 | Missing definition and malformed definition flag still locate the authored member value while preserving the independent diagnostic or limit | fixed | `cargo_multiline_member_legacy_default_features_keeps_value_location_for_each_definition_shape` verifies the member at 8:20 for valid, absent, and malformed workspace defaults. The malformed definition retains both side diagnostics at 6:20. The absent definition retains the member limit. All three report an unestablished effective flag. |
| R5-F4.9 | Rejected member inheritance selectors preserve independent diagnostics for a valid authored legacy flag | fixed | `cargo_multiline_member_legacy_default_features_keeps_diagnostic_beside_rejected_selectors` checks false and wrong-type selectors at 7:13, the member legacy value at 8:20, and the correct independent inheritance limit and unestablished state. |
| R5-F4.10 | Workspace definition legacy spelling is checked in the consuming package's edition and located at the declaring value | fixed | `cargo_multiline_workspace_legacy_default_features_uses_consumer_edition_and_declaring_span` verifies both sides at workspace 6:20 and an unestablished edition-2024 member value even with a canonical override. `cargo_multiline_workspace_legacy_default_features_does_not_use_root_package_edition` verifies edition-2021 and unused definitions in an edition-2024 root keep their declared values without a diagnosis. |
| R5-F4.11 | An unrecognized consumer edition leaves effective legacy default-feature flags unestablished while retaining edition and source evidence | fixed | `cargo_multiline_legacy_default_features_is_unestablished_in_an_unrecognized_edition` checks unrecognized string and wrong-type edition inputs against an edition-2021 control. The direct flag and the effective flags from the two inheritance sites become unestablished. The wrong-type edition retains its located diagnostic. |
| R5-F4.12 | An unusable matched definition's own selector cannot suppress the legacy-spelling diagnostic at its independently known value location | fixed | `cargo_multiline_workspace_legacy_default_features_keeps_value_diagnostic_beside_rejected_definition_selector` verifies two separately located root values at 6:13 and 7:20 and the surviving member inheritance limit. Both flag states are unestablished. |
| R6-F5 | Locate rejected lockfile values using their field spans | fixed | One lockfile field diagnostic path uses the captured value span in both record formats. Public, CLI, and decision controls passed. |
| R6-F5.1 | Current package-row locator on both sides uses the redacted source span | fixed | `lock_diagnostic_package_locator_uses_written_span_on_both_sides` proves `package.source`, index 0, line 6 column 10 on each side, redaction, and the expected lock row changes. |
| R6-F5.2 | Current row name, version and source empty/wrong-type spans and missing-field controls | fixed | `lock_diagnostic_package_values_use_written_spans` checks empty and wrong-type name, version, and source, the required-field header fallback, and the absent-source local row. Rejected rows carry uncertainty without false lock changes. |
| R6-F5.3 | Legacy root uses field spans and legacy field paths | fixed | The legacy value and locator tests verify `root.<field>` with no package index, each written value position, the required-field header fallback, local-source absence, and the redacted locator at line 4 column 10 on both sides. |
| R6-F5.4 | Whole-field, element, duplicate-row and absence controls preserve their locations and decisions | clean | `lock_diagnostic_whole_fields_and_rows_keep_scope_and_location` checks version, package list, bad element, legacy root, and duplicate positions and side limits. Valid, absent-source, and missing-field controls verify row pairing and absence behavior. Existing `lock_decision` and `lock_unreadable` tests verify results for unaffected names. |
| R6-F5.5 | Direct/inherited manifest controls and CLI JSON/plain projection | fixed | `loaders_lock_diagnostic_locator_points_to_the_value_in_json_and_plain` verifies line 6 column 10 and redaction in both outputs. Existing direct and inherited manifest locator controls pass with the authored value spans. |

### Progress

- starting the work on 'R6-F1 Edition-2024 dependency table eligibility' at 22:14:30
        - defect class: a semantically rejected dependency region keeps its entries usable when downstream consumers decide paths, membership, or dependency changes.
        - sweep: both package-table routes share the spelling reader. Workspace enrollment consumes parsed dependency declarations before effective resolution, and dependency comparison and reverse effects consume the resolved declarations afterward. Workspace definitions have no legacy alias.
        - offline Cargo metadata rejects an empty edition-2024 legacy table and a legacy table beside the canonical spelling. The advisory report should preserve the independently usable canonical declarations and diagnose the rejected extra spelling. A rejected or unresolved edition cannot establish a legacy-only region. Omission still uses the edition-2015 default.
        - baseline evidence: shipped `change repo --staged --json` showed false automatic membership and reverse effects for all four rejected table positions and for missing, wrong-type, and unsupported inherited editions. The shadowed legacy spelling emitted only a duplicate diagnostic. All probes used staged inputs in disposable unborn repositories.
        - shared edition eligibility now guards both workspace traversal and effective dependency publication. Legacy-only tables with a rejected or unresolved edition enter the existing unreadable-region check. Authored child diagnostics stay available through the existing resolver, while its computed dependency facts are discarded for ineligible entries.
        - focused verification passed 49 tests (10 new regressions) with no test at or above 5.0 s. Nextest execution took 1.836 s. The 4m20s recipe time included a 3m build and a documented macOS first-exec delay during test listing. The exec preflight passed in 0.154 s.
        - command: `just -f change-detection/justfile test legacy_dependency_table cargo_exception_spelling manifest_regions cargo_workspace_inheritance cargo_default_features_override cargo_direct_dependency_facts`
        - the first test invocation needed a positional name filter because the nested recipe lost filter expression quotes. The fixture initially addressed a span without its start position and was corrected. Shipped CLI probes independently reproduced all repaired shapes before the production edit.
- work completed for 'R6-F1 Edition-2024 dependency table eligibility' at 22:24:33

- starting the work on 'R6-F2 Ignored member dependency fields' at 22:24:48
        - defect class: an ignored consumer field invalidates a source identity already determined by the authoritative inherited definition.
        - offline Cargo metadata kept the workspace package, local path, and both members for valid and wrong-type ignored source/package values. The same held for registry, registry-index, version, and Git reference keys.
        - sweep: workspace enrollment selects the source through the path helper, effective manifest facts through the resolver, and impact traversal through the resolver's internal target. The shared guard suppresses any inherited source, including Git and registry definitions. The manifest comparison uses the resolved source identity and rejected fields from the selected definition.
        - recorded R6-F2.7–.9 for semantic comparison, non-path source siblings, and member Git reference keys. Keep the existing value diagnostics and authored-field bookkeeping independent of the effective facts.
        - a staged CLI probe on the pre-repair executable reproduced unresolved inherited Git and registry sources after adding a member path. Offline Cargo kept each definition's original source in the same fixture.
        - the repair removes the shared member-field veto from both automatic enrollment and effective resolution. Selector validation and source checks still run on the effective definition. No new parser, path interpretation, or report field is needed.
        - the initial focused build caught a test assertion using the limit field name for a diagnostic. The assertion now checks `Diagnostic::operation`.
        - focused verification passed 48 tests, including 21 new public cases. The slowest test took 1.128 s and none reached 5.0 s. Nextest execution took 2.929 s and the recipe took 1m13s including build and listing.
        - command `just -f change-detection/justfile test cargo_identity cargo_workspace_inheritance cargo_inherited cargo_rejected_scalar_fields_differ_from_absent_ones`
- work completed for 'R6-F2 Ignored member dependency fields' at 22:30:32

- starting the work on 'R6-F3 Cargo target discovery after rejected settings' at 22:30:48
        - defect class: rejected discovery settings are replaced with usable defaults, so conventional target identities are reported without evidence that their names and roots are valid.
        - offline Cargo metadata confirmed that explicit test targets disable automatic discovery for their kind in edition 2015 but not 2021. It also distinguished two roots for one name from two distinct explicit names sharing one root.
        - baseline staged CLI probes reproduced default targets after invalid flags/lists, explicit fields, a nameless declaration with a known path, and an explicit name reserved by a path absent from capture. Ambiguous implicit and duplicate explicit names produced known targets without a limit.
        - discovery will use the rejected declarations' known names and roots to identify affected conventional targets. Rejected lists with unreadable entries do not establish overrides for any name in the kind. An independent explicit declaration keeps its known identity.
        - the discovery pass distinguishes enabled, disabled, and unresolved automatic targets. It preserves valid explicit names and roots, reserves known names or paths from unresolved entries, and publishes independently valid conventional targets only after checking for collisions within a kind.
        - chose to withhold only the affected conventional identities when a rejected explicit entry has a usable name or path. Withholding the whole kind would lose separately established siblings. Unreadable list entries or unresolved entries with neither identity field still leave the whole conventional kind uncertain.
        - the Cargo context emits a source-file target limit for a suppressed root even when it also publishes a known target or an unresolved module path. The CLI projects the same report.
        - the first focused selection passed all 70 tests, including JSON and plain CLI output. The slowest was 1.196 s. Added three narrow controls for coexistence of target and module limits, both binary defaults, and package-name-dependent defaults before the final focused rerun.
        - the added coexistence test initially used a missing ordinary module, which the walker treats as absent. Corrected the fixture to use a missing explicit `#[path]` so it supplies a genuine unresolved module placement. The failed check never reached 5.0 s.
        - the corrected coexistence test passed alone in 0.072 s. A staged CLI probe independently carried both limits on the affected helper file.
        - final focused command `just -f change-detection/justfile test target_discovery cargo_explicit_targets cargo_edition_2015_explicit_targets cargo_exception_target cargo_exception_omitted_booleans cargo_module_walk cargo_unknown_module_paths` passed 73 tests with 569 filtered in 2.046 s and a 1m03s total recipe time. The slowest test took 1.100 s and none reached 5.0 s.
        - target comparisons use captured Git path bytes and the existing lexical join. No native path interpretation or report schema change was needed.
- work completed for 'R6-F3 Cargo target discovery after rejected settings' at 22:44:27

- starting the work on 'R6-F4 Side-local Rust test identities' at 22:44:43
        - defect class: declaration-text pairing stands in for candidate identity pairing, dropping context-only changes and assigning known identities to sides that did not establish them.
        - shared source files can contain a stable identity beside changed target or module identities. The sweep will follow both through grouping, record paths, and the CLI count.
        - staged CLI probes on the baseline reproduced missing identities across same-named package manifests, duplicated stable targets beside a renamed target, and two-path records when one target or module location was unestablished. Probes included a shared known alias beside an invalid auto flag and a modified test beside a rejected `autotests`.
        - distinct identities will use existing added and removed records with one path. A body edit can still be described when context is incomplete. In that case, a side-only modified record carries that side's evidence. A shared identity groups only the targets established on both sides.
        - focused nextest run produced the expected records in every new fixture, but the new shared-integration control failed its required module limit assertion. A missing explicit module path marked the walk incomplete without locating the cause when another target already placed the source file. The same silence applied when the target root could not yield module declarations. The absent-byte branch is defensive because captured blob entries normally keep a byte source or record a capture error.
        - package identity includes the owning captured manifest as well as the package name. Discovery and unresolved module targets are shared through the cached module walk. An unreadable target kind leaves its possible placements open, while a known target name scopes uncertainty to that target. The unchanged-text path only checks changes in actual placements and ownership.
        - the first focused run passed 99 of 100 tests. The assertion about a located module-path limit failed in 0.147 s. After repair, `cargo nextest run -p change-detection --test l1 -E 'test(=test_identities::unplaced_library_module_does_not_break_a_stable_integration_identity)'` passed the single regression in 0.123 s.
        - final focused command `just -f change-detection/justfile test test_identities source_test source_mixed source_scoped_in_file_reference rename_rust target_discovery analysis_file_local_evidence analysis_unreachable_test analysis_self_circular_module_path analysis_multifile_circular_module_path analysis_sibling_module_reuse parse_module_shared_by_lib_and_test_targets declaration_text_doc_attr cargo_module_walk cargo_unknown_module_paths` passed all 108 tests with 558 filtered. The test run took 2.942 s, the slowest test took 1.240 s, and the whole recipe took 2m22s with build and macOS listing.
        - the identity keys use the same captured Git byte paths on every OS. The parser cache, selected file scope, report shape, and compiled-test advisory boundary are covered by the regression suite.
- work completed for 'R6-F4 Side-local Rust test identities' at 22:58:58

- starting the work on 'R5-F4 Authored Cargo default-feature diagnostics' at 22:59:19
        - defect class: an authored field with enough local evidence for semantic validation is diagnosed only after an unrelated lookup or validation succeeds.
        - pinned Cargo 1.98.1 verifies that a workspace definition's legacy default-feature key is checked against the consuming package's edition. An edition-2024 consumer rejects it even with a canonical member override. An older or absent consumer can use or leave the definition without that rejection.
        - the sweep traced direct package dependencies, inherited member overrides, direct workspace-definition projection, and selected workspace definitions through effective default-feature facts and manifest comparisons. Shape-invalid values already have one parser diagnostic at their authored value, omitted values retain Cargo defaults, and two written spellings retain the existing duplicate diagnostic and canonical precedence.
        - baseline staged CLI probes reproduced the incomplete diagnostics for both rejected member selectors and the unusable matched definition. They also showed a missing workspace-key diagnostic for an edition-2024 consumer, a false workspace-key diagnostic from an edition-2024 root with an edition-2021 consumer, and falsely established legacy defaults under an unrecognized consumer edition.
        - the check runs before rejecting or selecting a member selector and validates each matched workspace value under the effective consumer edition. Standalone workspace-definition facts keep the declared flag because the template can serve multiple editions. Cargo 1.98.1 accepts some member underscore overrides. The analyzer retains the existing advisory member spelling diagnostic requested by the review.
        - the first focused run exposed a fixture mistake. An unrecognized edition string already becomes unknown without a shape diagnostic. The fixture now checks that string case and a wrong-type edition with its existing located diagnostic. The isolated corrected test passed in 0.288 s.
        - final focused command `just -f change-detection/justfile test cargo_multiline cargo_edition_2024_legacy_dependency_table cargo_inherited cargo_default_features_override cargo_workspace_inheritance lock_record_invalid_locator` passed 21 tests, with 651 filtered. Nextest execution took 1.916 s and the recipe took 5 s. The slowest test took 1.138 s and none reached 5.0 s.
        - the repair uses existing parsed spans and comparison facts. It adds no filesystem interpretation or report fields.
- work completed for 'R5-F4 Authored Cargo default-feature diagnostics' at 23:08:06

- advanced the analyzer version to 2 and updated the report examples and comparison-identity expectation. The existing schema version 1 supports all repaired records.

- starting the work on 'R6-F5 Cargo lockfile value diagnostic locations' at 23:08:36
        - defect class: a diagnostic uses an enclosing package record location even when the named written field already has its own span.
        - the sweep followed the shared TOML spans through both lockfile record forms, malformed records, locator redaction, whole-field and element validators, duplicate rows, row pairing, and the CLI diagnostic renderer. The manifest locator consumers already use the declaring value span.
        - the shipped CLI reproduced both location branches before repair. Each written empty or wrong-type name, version, and source, plus an unsanitizable source, pointed to the header in both record forms. The same probe confirmed that missing required fields used the header and an absent source produced a local row.
        - named-field diagnostics will use the shared TOML member span with a record fallback. Duplicate diagnostics and the row-level uncertainty limit keep their record location.
        - the focused selection passed 62 tests with 616 filtered and zero at or above 5.0 s. The slowest was 1.114 s. Nextest ran in 2.647 s and the full recipe took 1m31s with build and macOS listing. The selection included the comparison-identity controls for analyzer version 2.
        - command: `just -f change-detection/justfile test lock_diagnostic lock_record lock_decision cargo_exception_lockfile lock_unreadable cargo_lock manifest_invalid_locator cargo_direct_dependency_tables_use_declaring_manifest_and_actual_locator_key cargo_inherited_git_locator cargo_inherited_registry_index_locator root_interpretation`
- work completed for 'R6-F5 Cargo lockfile value diagnostic locations' at 23:13:23

- work completed for 'combined verification' at 23:17:40

### Completion Report

- outcome **complete**. Elapsed 1h 4m 5s from the recorded start to 2026-11-28T23:17:40-08:00.
- parent findings `6 = 6 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed`.
- instance and consumer rows `57 = 40 fixed + 5 already fixed + 12 clean`. No remaining finding or child IDs.
- verified repairs
        - `R6-F1` uses the captured edition for dependency-table eligibility, preserving independent membership, dependency comparisons, and side-local reverse effects.
        - `R6-F2` takes inherited source and package identity from the workspace definition while retaining diagnostics for authored member keys.
        - `R6-F3` scopes target uncertainty to the affected names, roots, or kinds and keeps independent candidates and module limits visible.
        - `R6-F4` retains old and new identities for exact Rust file moves and target, package, and module changes. Stable shared targets stay paired. A modified test can carry one side's path when the other side's context is incomplete.
        - `R5-F4` validates the member's authored spelling independently of inheritance. Workspace definition spelling uses the consuming edition and the declaring value's location.
        - `R6-F5` uses written value spans for current and legacy lockfile diagnostics and record spans for missing fields, duplicate rows, and record-level uncertainty.
- changed files in this cycle
        - Cargo implementation and unit controls `change-detection/lib/src/cargo.rs`, `cargo/deps.rs`, `cargo/lock.rs`, `cargo/manifest.rs`, `cargo/targets.rs`, `cargo/tests.rs`, and `cargo/workspace.rs`.
        - Rust and report implementation `change-detection/lib/src/side.rs`, `source/compare.rs`, `source/tests.rs`, and `report.rs`.
        - library Level 1 tests `change-detection/lib/tests/l1/cargo_identity.rs`, `main.rs`, `robustness.rs`, `root_interpretation.rs`, `target_discovery.rs`, and `test_identities.rs`.
        - CLI Level 1 tests `change-detection/cli/tests/l1/loaders.rs`.
        - documentation and skills `change-detection/README.md`, `change-detection/docs/report.md`, `change-detection/docs/change-report-v1.schema.json`, `.claude/skills/change-detection/SKILL.md`, and the published `use-change-detection` caller skill.
        - review records `review-6.md` and `log.md` in this feature directory.
- final verification on macOS
        - `just test` in `change-detection/` passed all 678 Level 1 tests across the library and CLI with zero skipped and zero at or above 5.0 s. Nextest took 12.521 s. The slowest test ran in 0.967 s. The suite includes all six repairs, report schema validation, and comparison identity with analyzer version 2.
        - `just lint` in `change-detection/` passed for both crates.
        - `just check-tier-coverage change-detection` found zero stranded tests. The contracts exercised here use Level 1 API and CLI fixtures.
        - `just build` in `change-detection/` built both crates.
        - `just publish-skills` in `change-detection/` composed and published the caller skill with link verification. The installed schema is byte-identical to the source.
        - `git diff --check` passed. Structural JSON Schema comparison verified schema version 1 and confirmed only descriptions changed. All five current report examples specify analyzer version 2.
        - verification stayed on macOS because the new decisions use captured Git path bytes, the existing lexical joins, and parser spans. They introduce no native path, terminal, or OS-specific behavior.
- no deferred performance measurement and no author decision items.

## Implementation of Review Findings #7

> **started at:** 2026-11-28T23:27:22-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-7.md'
- this is iteration 7 of the review-to-implement cycle
- set the review's `implemented` flag to `false` and verified it with `md get`
- reconciled the two high findings in the frontmatter with the body and recurrence. No blocked findings, author rulings, or standalone follow-ups were listed.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R7-F1 | Invalid declared test inputs can produce cross-package effects | fixed | All ten child rows verified. Focused nextest passed 20 tests. The independent staged CLI emitted exactly two eligible candidates and seven indexed diagnostics. |
| R7-F1.1 | Owning package source gets a located diagnostic and no self-candidate | fixed | API eligibility matrix and `loaders_cargo_source_input_reports_eligible_candidate_and_locates_rejected_element` assert the owning-package value span and no self-effect. |
| R7-F1.2 | Non-source paths get a located diagnostic and no declared effect. Supplied Markdown readers still bind. | fixed | API eligibility and prompt fixtures reject the non-source declaration, retain exactly the eligible candidates, and bind the supplied Markdown reader on both sides. |
| R7-F1.3 | Internal prompt directories contribute no declared effects | fixed | `cargo_source_inputs_prompt_exclusion_applies_to_declarations_and_supplied_facts` exercises all three directories. The planner accepts the valid declaration syntax and filters its effects, so prompt eligibility alone emits no diagnostic. |
| R7-F1.4 | Non-normalized or missing paths and symlinks get located diagnostics and no effect. Captured deletion-side regular files are eligible. | fixed | API matrix and committed Git-mode tests locate malformed, absent, symlink, and gitlink elements with no effect. Deletion test keeps the old candidate and reports the stale head entry. |
| R7-F1.5 | Repeated paths diagnose the repeat and keep the first eligible declaration | fixed | `cargo_source_inputs_validate_each_path_and_keep_the_first_valid_entry` checks the duplicate index and exactly one effect per eligible side. |
| R7-F1.6 | Absent, empty, wrong-type, empty-string, mixed, and valid controls preserve shared validator and plain-output behavior | clean | Existing shared validators retain absent, empty, wrong-field, and per-element outcomes. The API shape matrix and CLI JSON/plain control assert exact candidates and value locations. |
| R7-F1.7 | Supplied readers, references, and coverage retain prompt and staging-only exclusions and ordinary non-source binding | clean | Prompt fixture verifies both covered and uncovered excluded paths, exact ordinary reader effects, and no incomplete-coverage limit. Existing staging-only capture fixture still emits neither declared nor supplied effects. |
| R7-F1.8 | A rejected package name still allows indexed diagnostics for independently invalid input paths | fixed | `cargo_source_inputs_diagnostics_do_not_need_a_valid_package_name` reproduces the missing diagnostic before repair and verifies no candidate from the unnamed side. |
| R7-F1.9 | Planner path and suffix rules retain directory-boundary neighbors and lowercase matching | fixed | Root-package and path matrix fixtures check scope, uppercase scripts, and leading-dot names. A committed Git-object fixture checks Unicode suffix folding. All 37 suffixes match the planner. |
| R7-F1.10 | The report bounds distinct records per origin after combining declared, supplied, and documentation relationships | fixed | Public mixed-batch test reproduced 10,001 records and now checks exact retention at and above the bound, stable ordering, and one impact limit. Documentation cap control passed independently. |
| R7-F2 | Rust reports lose test roles and target identities established by module placement | fixed | All fourteen child rows verified. The focused runs passed 101 Change Detection and eight Tree Hugger tests. Independent staged CLI probes checked roles, placements, and matching limits. |
| R7-F2.1 | Direct test-gated external module gives its helper the test role and conditional limits while preserving the test placement | fixed | `gated_module_conventional` and the staged probe verify the test-only helper, stable library placement, and limit on the changed file while its parent stays unchanged. |
| R7-F2.2 | Inline ancestry, nested imports, and literal path attributes carry the gate and known placement | fixed | Inline-ancestor, out-of-line-ancestor, and literal-path regressions assert exact roles, full module paths, and a conditional limit without spurious unknown identity. |
| R7-F2.3 | Mixed test and production placements give an ordinary helper both roles and retain both module identities | fixed | `module_placement_combines_test_and_production_aliases` checks both ordinary roles and both exact module identities while the attributed test stays test-only. |
| R7-F2.4 | Non-test cfg carries uncertainty across literal paths, and dynamic paths still report unknown paths | fixed | The non-test, compound, and non-path cfg_attr fixtures retain production and report a conditional limit. The existing dynamic path control keeps unknown module paths. |
| R7-F2.5 | Shared build-script source keeps the build limit and ordinary test target with the crate-root module | fixed | `build_script_shared_with_test_retains_both_roles_and_known_root` and the CLI JSON/plain control keep the build limit and known test root, with no spurious target or module limit. |
| R7-F2.6 | Inline, ordinary external, integration, bench, and example controls keep their established roles and identities | clean | The existing mixed-role, conventional module-walk, target-discovery, and build-script controls retain exact roles, known integration, bench, and example targets, and the separate script limit. |
| R7-F2.7 | Inner cfg at a file root or inline module reaches external modules | fixed | Captured syntax facts and the external-module regressions confirm literal test roles, non-test conditional limits, and stable module paths. |
| R7-F2.8 | Same-file inner conditional attributes limit the declarations they guard | fixed | `module_placement_inner_gates_locate_same_file_changes_only_within_scope` verifies the exact attribute lines and excludes the inline limit for an independent sibling edit. |
| R7-F2.9 | Alternative routes with the same alias and file carry both roles through descendants and deduplicate identity | fixed | The isolated red-first descendant test now passes and the staged probe emits both roles and one test placement. Rustc lists exactly `helpers::probe` for the same-alias fixture. |
| R7-F2.10 | A file shared by an example and a library retains both roles and exact targets | fixed | `module_placement_example_and_library_share_roles_and_candidate` and the staged CLI probe verify both roles and both targets under one root identity. |
| R7-F2.11 | Build-script status does not mask known ordinary target additions or removals | fixed | `build_script_does_not_mask_known_addition_or_removal_of_shared_target` tests both directions at an explicit script path. Build-only source tests keep their existing unresolved candidate behavior. |
| R7-F2.12 | Direct plain and raw literal paths resolve. Built-in conditional overrides in the tested forms remain unresolved, and qualified attributes keep the conventional path. | fixed | Staged and captured tests cover nested cfg_attr, raw direct and nested spellings, and a qualified attribute whose conventional path stays known. |
| R7-F2.13 | Gate changes stay side-local and never change the test identity on their own | fixed | Gate change tests verify the new-side limit, the exact role union, and absence of a test change when the declaration text and target identity stay fixed. |
| R7-F2.14 | Placement variants reuse the request-scoped content parse cache | clean | `parse_module_shared_by_lib_and_test_targets_is_extracted_once_per_content` checks the exact parse set, both targets, and the independently expected unchanged and added declarations. |

- starting the work on 'R7-F1 Invalid declared test inputs can produce cross-package effects' at 23:29:14
        - defect class: a configuration declaration establishes a relationship after validating its value's shape without checking whether its target is eligible for that relationship.
        - traced the shared Cargo table and list validators, package identity and manifest-directory collection, impact joining, changed-path eligibility, relationship normalization, and JSON/plain diagnostics. This metadata has one reader and one declared-candidate projector. Reverse Cargo dependencies come from effective path records. Supplied reader records and coverage use their own inventory binding and will retain their established behavior.
        - the planner checks normalized repository-relative spelling, its case-insensitive source suffixes, a regular file, uniqueness, and whether the path lies under the declaring manifest directory. I will apply the same inputs on each captured side, reuse the Cargo byte-path helpers, and keep prompt exclusion at the impact join because the planner accepts existing prompt source as declaration syntax and excludes it during candidate scanning. The spec rules out a planner dependency.
        - the sweep also found that a rejected package name prevents all semantic source-input diagnostics despite the analyzer still knowing the declaring directory and written values. A regression will exercise those independent diagnostics and require no candidate for an unnamed declarer. Root packages, directory-boundary neighbors, uppercase script suffixes, hidden extension-only names, gitlinks, and normalized separators will be included in the scope and inventory checks.
        - the public unnamed-package regression reproduced the diagnostic loss before implementation. Nextest returned the expected empty diagnostic list where the authored self-path required an indexed diagnostic at app/Cargo.toml:57:3.
        - compared the suffix rules against the planner, including a non-ASCII spelling the planner lowercases to an accepted suffix. A staged Git-object probe reproduced the mismatch with ASCII-only folding. The analyzer now uses the same lowercase comparison, and the committed-object regression checks the positive source path alongside symlink and gitlink rejections.
        - the first focused run caught two fixtures that used a helper requiring an empty diagnostic list. The committed nonregular entries and the staging-only declaration now assert the expected indexed rejections on each side, the completed outcome, and the unchanged relationship controls.
        - the projection sweep found another contract gap. Independently capped producers and separate supplied fact batches could jointly exceed the 10,000-record bound for one origin. A public comparison fixture combines a valid declared candidate, documentation, and overlapping matching reader batches, with controls at and above the bound.
        - isolated capture reruns passed at 0.075 s and 0.145 s. The origin-bound fixture passed its at-bound control and reproduced 10,001 emitted relationships at the first overflow before the repair.
        - the report joins all producers, deduplicates full relationship records, and applies the documented per-endpoint cap in the existing report order. The documentation analyzer shares the cap implementation and keeps its own existing limit. Small reports still go through ordinary normalization alone.
        - a direct comparison of the two suffix tables found all 37 entries equal. This repair uses captured Git bytes and lexical joins, so it adds no native path resolution.
        - the final focused command `just test source_input source_inputs declared_test_input test_input_facts staging_only prompt` passed 20 tests, with 667 filtered and zero at or above 5.0 s. Nextest took 1.649 s and the slowest test took 1.147 s. Both the isolated combined-cap regression (0.532 s) and the isolated documentation-cap control (0.019 s) passed.
        - the public API and CLI test evidence covers the declared-input decision, both compared inventories, shape and semantic locations, continued valid siblings, prompt eligibility at the join, supplied reader and coverage controls, and full relationship deduplication before the output cap.
- work completed for 'R7-F1 Invalid declared test inputs can produce cross-package effects' at 23:42:26

- starting the work on 'R7-F2 Rust reports lose test roles and target identities established by module placement' at 23:43:05
        - defect class: a file placement loses its gate or a coexistence decision drops an independent placement before roles, test identities, and analysis limits are determined.
        - traced Tree Hugger's literal module and attribute extraction, the shared Rust parse cache, Cargo's per-target queue and uncertainty map, source role and limit projection, candidate eligibility and grouping, and the common report renderer. A cached parse holds facts about the written imports, while every visit needs to retain the gate of its own route.
        - the traversal's visited key also collapses distinct gates when two conditional imports of the same module name resolve to the same file. This can erase a role for that file and its descendants even though candidate identity should deduplicate them. The role classifier separately omits examples when another target supplies a production placement. Build-script status independently masks ordinary placement lookup and suppresses known target additions and removals at the pairing step.
        - file-root and inline-module inner attributes are test context in Tree Hugger's declaration flags, but the external module facts do not carry those gates. The regressions cover outer and inner gate producers, multiple visits with one identity, and build-script coexistence downstream. Unresolved placement keeps the existing target/path limits and the conditional logic will use captured syntax without evaluating cfg predicates.
        - the isolated same-alias descendant regression failed on the previous analyzer with a production-only helper. Staged CLI reproductions also confirmed no limit for edited declarations behind inner cfg attributes, a false conventional identity under a nested cfg_attr path override, and a missing removal when an explicitly named build-script test target disappears.
        - the module extractor now records conditional routes and inner attribute spans from the same parsed tree. Cargo keeps distinct visits across gates and reuses the content cache. Test selection and grouping use only deduplicated target and module identities, while declaration roles and limits retain every route's context. Build-script status preserves its own limit and ordinary placements, and no longer suppresses a definite ordinary target addition or removal.
        - a staged probe with raw cfg_attr and path names previously assigned a false conventional path. A second probe with the inactive qualified attribute path::tool returned unknown paths. The same token-tree path check now handles direct and nested overrides with raw spellings and keeps the conventional path for a qualified attribute.
        - the focused Change Detection command `just test test_identit module_placement gated_module build_script mixed_roles source_ cargo_module_walk cargo_unknown_module_paths parse_sharing` passed 101 tests with 609 filtered. Nextest took 2.842 s. The slowest test took 1.176 s, and zero reached 5.0 s. The suite verifies production and test role unions, precise side and scope limits, unchanged test identity, exact candidate sets, CLI JSON/plain output, and reuse of the request-scoped parse cache.
        - the OS skill check found no native path behavior in the repair. Target and module discovery retain captured Git bytes and existing portable joins.
        - Tree Hugger's focused `just test captured_rust` passed eight tests with 5,827 filtered. Nextest took 0.229 s. The slowest test took 0.035 s, and zero reached 5.0 s. The capture fixture checks both inner scope spans, direct and nested path handling, raw attribute spellings, and the retained literal path under an unrelated qualified attribute. The captured fields stay outside the persisted symbol index.
        - `git diff --check` passed.

- work completed for 'R7-F2 Rust reports lose test roles and target identities established by module placement' at 00:00:01

- starting the work on 'combined verification' at 00:00:44
        - advanced the analyzer version to 3 and updated report examples and the comparison identity control. The report wire schema remains version 1.
        - the initial combined test and tier scan were terminated before test execution after a wrapped compiler stopped making progress and held the Cargo build lock. Both returned 143. Kache's doctor and stats completed, so the retry uses the documented invocation-local `KACHE_DISABLED=1` switch and runs the gates serially.

- work completed for 'combined verification' at 00:24:58

### Completion Report

- outcome **complete**. Elapsed 57m 36s from the recorded start to 2026-11-29T00:24:58-08:00.
- parent findings `2 = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed`.
- instance and consumer rows `24 = 20 fixed + 4 clean`. No open finding or child IDs.
- verified repairs
        - `R7-F1` validates declared source paths against the captured declaring side, diagnoses each rejected element, preserves independently valid entries and deleted old-side sources, and excludes internal prompt effects. The report applies the 10,000-record cap across producers after deduplication.
        - `R7-F2` preserves side-local gates on the verified conventional and direct literal module routes, keeps test and production roles across the tested alternate routes, reports conditional and dynamic-path uncertainty, and retains known ordinary targets on shared build-script roots.
        - Change Detection uses analyzer version 3. The schema-version-1 file is byte-identical to its pre-cycle version, and all five report examples parse with the current versions.
- changed files in this cycle
        - Change Detection implementation and unit checks `change-detection/lib/src/cargo.rs`, `cargo/manifest.rs`, `cargo/targets.rs`, `cargo/tests.rs`, `documentation.rs`, `documentation/tests.rs`, `impact.rs`, `lib.rs`, `report.rs`, `side.rs`, `source/compare.rs`, `source/facts.rs`, and `source/tests.rs` under `lib/src/`.
        - Change Detection Level 1 API tests `change-detection/lib/tests/l1/analysis.rs`, `capture.rs`, `robustness.rs`, `root_interpretation.rs`, and `test_identities.rs`. CLI JSON and plain controls are in `change-detection/cli/tests/l1/loaders.rs`.
        - Tree Hugger captured syntax extraction and tests `tree-hugger/lib/src/file/captured.rs`, `tree-hugger/lib/src/file/extract/flags.rs`, `tree-hugger/lib/src/lib.rs`, and `tree-hugger/lib/tests/l1/captured_rust.rs`.
        - Documentation and skills `change-detection/README.md`, `change-detection/docs/report.md`, `change-detection/docs/use-skills/use-change-detection/SKILL.md`, `.claude/skills/change-detection/SKILL.md`, `tree-hugger/lib/README.md`, `tree-hugger/docs/library.md`, `.claude/skills/tree-hugger/api-reference.md`, and the published Change Detection caller skill.
        - Cycle records `review-7.md` and `log.md` in this feature directory.
- final verification on macOS
        - `just test` in `change-detection/` passed all 710 Level 1 tests with zero skips and zero at or above 5.0 s. Nextest took 14.158 s, and the slowest test took 0.988 s. The suite verifies both findings, the wire schema, and comparison identity with analyzer version 3.
        - `just test` in `tree-hugger/` passed all 5,835 Level 1 tests with zero skips and zero at or above 5.0 s. Nextest took 128.849 s, and the slowest test took 2.097 s. This includes the captured extraction checks for inner gates, literal and nested paths, and qualified attributes.
        - `just lint` and `just build` passed in both package areas. `just check-tier-coverage change-detection tree-hugger` found zero stranded tests. These behaviors are exercised through captured bytes and hermetic API and CLI fixtures at Level 1.
        - Separate staged CLI probes asserted exactly two eligible declared candidates, seven indexed diagnostics, and eleven Rust placement and limit scenarios. A separate rustc probe listed one test for two conditional imports of the same module alias.
        - `just publish-skills` in `change-detection/` passed with link checks. The installed schema is byte-identical to the source. `git diff --check` passed.
        - The interrupted first attempt returned 143 before test execution. The serial retry used invocation-local `KACHE_DISABLED=1`. It completed both full test gates, and the remaining checks used the same local setting.
        - The OS skill review found no native path or process changes. The checks use captured Git paths, existing portable joins, and parsed Rust syntax. No separate Windows run was warranted.
- no deferred performance measurement and no author decision items.

### Record correction, 2026-11-29 (review 8)

The path-attribute ledger row described conditional overrides as the only
unresolved cases and the completion summary described module placement
without limiting that claim to the verified routes. In a temporary staged
repository, `#[path = "custom"] mod tests { mod support; }` left the
child's module path unknown and its ordinary helper in the production role
even with an enclosing `#[cfg(test)]`. An explicit test sharing the build
script root also left production context off the root's child module.
The reviewer checked both with staged JSON. Plain output showed the
unknown module path, and the fixture compiled with `rustc --test` listed
the expected test name with `--list`. The original ledger fixtures still
pass. The revised entries describe the verified routes, and review 8
records the additional cases.

## Implementation of Review Findings #8

> **started at:** 2026-11-29T00:37:26-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-8.md'
- this is iteration 8 of the review-to-implement cycle

- the review's `implemented` flag was confirmed `false` before repairs. The review names three findings, reports no blockers, and requests no author rulings.
- the empty skill name does not identify a skill. The change-detection skill applies to this package.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R8-F1 | Rust re-exports lose their evidence in the report | fixed | Public library and CLI evidence, extractor controls, cache upgrade, and both provenance goldens passed. |
| R8-F1.1 | Changed named forward keeps both located leaves and supported confidence | fixed | `reexport_named_edits_keep_both_leaves_and_unassigned_ranges` checks both exact syntax spans and source ranges. |
| R8-F1.2 | Alias rename, nested forward and restricted visibility preserve scope, spelling and side | fixed | `reexport_alias_scope_and_visibility_are_preserved` checks four side-local effects and the two written visibility forms. |
| R8-F1.3 | Grouped and self imports retain edited leaf evidence without selecting unchanged siblings | fixed | `reexport_grouped_and_self_edits_keep_only_changed_leaves` checks four exact leaves and excludes the unchanged sibling. |
| R8-F1.4 | Wildcard narrowing and namespace alias keep written observations and membership uncertainty | fixed | `reexport_wildcard_and_extern_crate_stay_advisory` checks wildcard, named, and namespace effects with exact unresolved limit origins. |
| R8-F1.5 | Conditional forwarding edits retain both sides and a conditional boundary | fixed | `reexport_direct_and_enclosing_gates_affect_only_their_leaves` checks both sides and located limits. |
| R8-F1.6 | Same-file changed declaration reaches unchanged alias and ordinary call, and unresolved source stays advisory | fixed | `reexport_unchanged_alias_reaches_only_the_bound_changed_declaration` checks exact forwarding targets and ordinary call effects on both sides. |
| R8-F1.7 | JSON and plain render forwarding effects from alias edits | fixed | `reexport_alias_edit_reaches_json_and_plain_effects` passed in the full Change Detection suite in 0.150 s. |
| R8-F1.8 | Private/local uses, macro bodies and malformed syntax retain the range and uncertainty controls without false forwards | clean | `reexport_private_local_macro_and_malformed_controls` verifies zero forwards for the original negatives and preserves the macro limit and recovered range. |
| R8-F1.9 | A changed file or ancestor cfg predicate produces side-local effects for the enclosed forward | fixed | `reexport_direct_and_enclosing_gates_affect_only_their_leaves` covers item, module and file conditions with unaffected siblings. |
| R8-F1.10 | Absolute path lookalikes and comments do not cause false bindings or disclose source text | fixed | `reexport_path_comments_and_absolute_lookalikes_are_kept_safe` and `reexport_qualified_groups_and_wildcards_keep_the_root` check exact written paths, confidence, and omitted comment text. |
| R8-F1.11 | Edition-sensitive imports in a child file receive confidence only when the captured route establishes the binding | fixed | Compiled Rust 2015 and 2021 controls select different modules. `reexport_non_root_implicit_lookup_remains_advisory_in_rust_2015` checks no false local link and a positive `self::` link. |
| R8-F1.12 | A same-file forward to a declaration inside a gated module preserves the target's conditional boundary | fixed | `reexport_changed_target_keeps_an_enclosing_module_gate` checks the forwarded target and limit for outer and inner cfg forms. |
| R8-F1.13 | A changed enum variant reaches its established named forwarding alias | fixed | `reexport_changed_enum_variant_reaches_its_named_forward` checks the scoped effect and forwarding name on both sides. |
| R8-F1.14 | Repeated anonymous leaves keep the changed occurrence and malformed siblings keep independent valid forwards | fixed | `reexport_repeated_anonymous_alias_points_to_the_removed_leaf` and `reexport_damaged_statement_does_not_hide_a_valid_sibling` check exact occurrence locations and no extra forwards. |
| R8-F1.15 | Tree Hugger's persistent cache refreshes forwarding facts from the previous extractor revision | fixed | `entry_from_extractor_revision_fifty_five_is_not_served_after_rust_reexport_path_repair` passed in 0.147 s. |
| R8-F1.16 | The private `pub(in self)` restriction does not create a forward on `use` or `extern crate` | fixed | Compiler syntax control plus `reexport_private_local_macro_and_malformed_controls` and the Tree Hugger restriction case. |
| R8-F1.17 | Damaged forwarding syntax remains limited when its tokens occur inside a parser error node | fixed | The isolated case reproduced exit 100, then passed in 0.026 s after the token traversal retained error nodes. Added malformed use and extern cases with embedded comments. |
| R8-F1.18 | The Tree Hugger JSON golden records revision 56 provenance | fixed | The isolated test reproduced exit 100, then passed in 1.383 s after the 94 revision stamps were updated. |
| R8-F1.19 | The Tree Hugger JSONL golden records revision 56 provenance | fixed | The isolated test reproduced exit 100, then passed in 1.378 s after the 94 revision stamps were updated. |
| R8-F2 | Rust module walks omit statically resolved placements | fixed | All required placement, pairing, role, limit and cache cases below passed in the 162-test focused macOS run. |
| R8-F2.1 | Gated inline literal override reaches the child, role, identity and limit | fixed | `gated_module_under_inline_path_override` failed before the repair and passed with the exact inferred identity, test-only role and conditional limit. |
| R8-F2.2 | Flat, mod.rs, explicitly routed parent, two inline overrides and child literal compose their respective directories and identities | fixed | The `gated_module_under_*` fixtures assert exact full names. Rust compiler probes independently verify the flat, mod.rs, explicit and composed directory bases. |
| R8-F2.3 | Independent ordinary route keeps both identities and roles, plus the reached gate limit | fixed | `inline_path_override_keeps_an_independent_ordinary_alias` checks both module paths, roles and the child limit. |
| R8-F2.4 | Inline alias move pairs as old removal and new addition with known paths | fixed | `inline_path_override_alias_rename_changes_only_the_old_and_new_placements` verifies the exact side-local records. |
| R8-F2.5 | Cross-package import keeps source ownership and consuming test placement and both roles | fixed | `test_placement_crosses_into_another_packages_module_without_changing_owner` checks the file owner, both targets and both roles. |
| R8-F2.6 | Cross-package explicit root and ownerless workspace source keep consuming package and target identity | fixed | `explicit_target_root_crosses_into_another_package` and `test_placement_reaches_ownerless_workspace_source` verify exact consuming identities and exclude an invented owner. |
| R8-F2.7 | Default and explicit build-script descendants keep build limit and unknown ordinary target where applicable | fixed | `default_build_script_reaches_conventional_child`, `explicit_build_script_reaches_relocated_child` and a gated build control verify roles, limits and candidate fallback. |
| R8-F2.8 | Shared build/test descendant keeps ordinary test identity, both roles and build limit | fixed | `build_script_and_ordinary_test_share_a_descendant` checks one ordinary identity, production and test roles, and the build limit. |
| R8-F2.9 | Conventional, direct literal and shared-root controls retain exact identities, roles and limits | clean | The existing conventional targets, inline nesting, literal paths, and coincident build and test roots retain the asserted paths, roles and limits. |
| R8-F2.10 | Conditional, escaped, ambiguous and circular paths preserve uncertainty and independent known placements | clean | `conditional_and_escaped_inline_paths_keep_the_ordinary_alias`, direct and nested cfg_attr controls, and ambiguous and circular cases assert known placements and uncertainty. |
| R8-F2.11 | A conventional inline ancestor inside a flat external module consumes the flat directory component before a later override | fixed | `gated_module_under_flat_parent_with_conventional_then_explicit_inline_paths` and the compiler probe establish the same complete module chain. |
| R8-F2.12 | Side-specific consuming package identity reaches matching, fallback uncertainty, and candidate grouping | fixed | Exact assertions cover same-name manifest groups, an unreadable consuming manifest, an unrelated manifest, and owner-side path uncertainty. |
| R8-F2.13 | The expanded route index reuses one content parse and preserves independently known placements on each side | fixed | `parse_cross_package_ordinary_and_build_placements_share_captured_content` requires exact roles, targets and the build limit, with one parse for each of four distinct source texts. |
| R8-F2.14 | An unreadable alternative conventional file preserves uncertainty without losing the stable route | fixed | `unreadable_alternate_module_leaves_the_existing_target_uncertain` injects the read failure and checks the exact surviving target and uncertain placement. |
| R8-F2.15 | A file serving as an ordinary root and a build-script descendant leaves crate-root forwarding confidence unresolved | fixed | `build_descendant_qualifies_the_ordinary_crate_root_reexport` verifies both sides' syntax effect with unresolved confidence. |
| R8-F3 | Raw identifier spelling can change a Rust test identity | fixed | The 116 focused Change Detection cases, the exact NFC control, and nine focused Tree Hugger cases all passed. |
| R8-F3.1 | Direct conventional and literal module lookups keep a consistent raw-module identity | fixed | `raw_identifier_module_paths_keep_written_lookup_and_shared_candidate_spelling` checks conventional and explicit file lookup with the same canonical first segment. |
| R8-F3.2 | Enclosing inline and local test containers use the same identifier identity | fixed | The inherited inline fixture and `raw_identifier_module_paths_keep_written_lookup_and_shared_candidate_spelling` verify the complete canonical paths. |
| R8-F3.3 | Optional raw prefix edits preserve candidate identity and source change | fixed | `raw_identifier_inline_ancestor_spelling_edit_pairs_containment` and `raw_identifier_test_spelling_edit_pairs_function_and_reports_source_change` verify matching without added or removed identities. |
| R8-F3.4 | External alias control stays stable and reserved raw function body yields one modified test | fixed | The external spelling control keeps its stable identity, and `raw_identifier_reserved_test_name_stays_paired_and_normalizes_unknown_endpoints` checks a single modified candidate and normalized limit names. |
| R8-F3.5 | Raw spelling at the test attribute producer and candidate eligibility decision preserves test identity | fixed | `raw_identifier_test_attributes_keep_ordinary_and_qualified_candidates` checks both supported forms and written source changes. |
| R8-F3.6 | Raw spelling of the cfg attribute and test predicate preserves inherited gates, roles, and limits | fixed | Direct, file-inner and inline-inner fixtures verify test-only roles and limits. Compound and value predicates keep their conditional limit without acquiring a test-only role. |
| R8-F3.7 | Unresolved-reference hints compare semantic names and retain the written declaration origin | fixed | `raw_identifier_unresolved_reference_limit_keeps_written_origin` verifies the semantic match and written evidence. |
| R8-F3.8 | Raw spelling of the include macro preserves the generated-code limit without matching other macros | fixed | `raw_identifier_include_macro_preserves_generated_code_limit` verifies the affected location and excludes the unrelated macro. |
| R8-F3.9 | Forwarding lookup and scope comparison use semantic names while preserving written effect evidence | fixed | `raw_identifier_forwarding_scope_edit_preserves_the_binding_and_written_evidence` verifies unchanged binding and exact side-local written spellings. |
| R8-F3.10 | Alternate conditional routes through raw and plain aliases keep both roles and one candidate | fixed | `raw_identifier_aliases_share_one_identity_with_both_roles` asserts the exact candidate set, mixed roles, and conditional limit. |
| R8-F3.11 | Canonically equivalent Unicode identifiers share a paired candidate and preserve authored declaration spelling | fixed | `raw_identifier_unicode_spellings_share_the_semantic_candidate_label` passed in 0.123 s. Both compiler fixtures also list `entrée::café`. |

### Progress

- starting the work on 'R8-F1 Rust re-exports lose their evidence in the report' at 00:38:03
        - defect class: extracted forwarding observations disappear between captured syntax, side-local comparison, and the effect consumers.
        - swept the captured Reexports query, Rust's named/grouped/self/glob/extern and visibility readers, syntax and macro coverage, the request cache, declaration pairing, byte ranges, effects and limits, the combined bound, JSON serialization, and the plain/terminal adapter. Import markers identify syntax but do not resolve the forwarding target.
        - will compare leaf identities without their offsets so an edited sibling or line shift does not select unchanged forwards. The existing endpoints and evidence can distinguish written forwarding from resolved same-file declaration effects. The public input is Rust syntax, so the configuration robustness matrix does not apply.
        - found two sibling projection cases to verify: an outer/inner enclosing cfg predicate can change while the leaf text stays identical, and path or visibility comments must never leak through projected names. Rust's captured extractor also needs to distinguish a rooted single name from a root-relative or ordinary local name.
        - independent baseline CLI controls confirmed the reproduction for the later placement and spelling findings. The staged flat override reported a null module path, the cross-package fixture listed only the source owner's target, the shared build descendant missed its build limit, and changing optional raw spellings yielded an addition and a removal.
        - compiler controls confirmed that the first literal inline override in an ordinary flat external module resolves from the source directory, while a preceding conventional inline ancestor first consumes the flat module's directory component. The root, flat, mod.rs, explicit parent, composed override, and independent alias path fixtures listed their expected tests. A separate raw spelling control listed the same optional name with and without the prefix, and preserved raw display prefixes for reserved names.
        - the forwarding representation uses existing relationships with `evidence.reexport`, `occurrence` and `confidence`. An edit originates at its changed statement, and a changed declaration can independently reach a same-file alias through a proven local module chain. The target uses its scoped export name and written `pub` form. A wildcard is a single written observation with an unresolved limit.
        - terminated the initial focused attempts before nextest execution. The same wrapped compiler sat at 0% CPU for over three minutes under KACHE_DISABLED=1, which bypasses cache lookup but retains the wrapper. Retrying with invocation-local RUSTC_WRAPPER="".
        - independently compiled Rust 2015 and 2021 controls from the parent audit demonstrated that matching a bare path in a non-root file can bind the wrong module. Rootless paths now require a locally established crate-root placement, or a self/super anchor. Added coverage for the Rust 2015 lookalike, the positive explicitly anchored link, and a changed declaration behind a target module's outer/inner gate.
        - added a repeated anonymous forward control so the selected occurrence is the removed leaf even when another leaf has identical syntax.
        - the installed pre-repair Tree Hugger reported `pub(in self) use` as forwarded even though the compiler accepts it as a private restriction. Added controls for both private spellings on `use` and `extern crate`. Added a revision-55 stale-cache fixture for the forwarding path repair.
        - compiled a rooted use group using Rust 2015 and reproduced its lost root marker with the old Tree Hugger binary. A rooted wildcard likewise lost its explicit root in extracted syntax. Root qualifiers now survive the direct, grouped, self, and wildcard expander branches.
        - the wrapper-free verification rebuilt Tree Hugger and Change Detection, then two parallel compiler processes building the link-enabled CLI targets stopped progressing for nearly three minutes. Terminated that invocation before nextest ran and retried with one build job and incremental compilation disabled for the command.
        - confirmed with rustc that a raw cfg attribute is accepted and reproduced the false unconditional flag in the old extractor. The direct and file-inner gate controls now include raw attribute naming and an extra comment token.
        - rustc compiled a named forward of an enum variant, and the prior CLI reported the edited variant without its forwarding site. The public regression covers a changed discriminant and its unchanged alias. The path matcher accepts a final visible enum and its named variant in addition to module-level declarations.
        - the serial nonincremental build also stopped before nextest, this time in the biscuit-terminal library compiler with no child process and no measurable CPU for over 90 seconds. This reproduces the stall outside CLI linking. Retrying the declared Change Detection library integration target directly through nextest with both wrappers disabled, one build job, and the usual incremental profile.
        - the reduced library-target run completed under macOS. `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p change-detection --test l1 -E 'test(reexport) | test(declaration_changed_use)'` passed all 15 selected tests. Nextest took 0.978 s, the longest selected test was 0.804 s, and 545 tests were filtered. The build took 6m 01s.
        - the focused Change Detection CLI and Tree Hugger command `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p change-detection-cli -p tree-hugger -p tree-hugger-cli --test l1 --test symbols -E 'test(reexport_alias_edit_reaches_json_and_plain_effects) | test(captured_rust) | test(symbols_reexports_rust) | test(revision_fifty_five_is_not_served)'` rebuilt dependencies and stopped in the biscuit-terminal compiler. Reading and verifying the mapped bytemuck derive library's code signature returned 0 but did not resume compilation. Terminated the compiler at 3m 35s of process lifetime after more than two minutes with no measured CPU. Nextest returned 101 before enumeration. The JSON/plain CLI assertion and Tree Hugger cache-upgrade check require the final area gates. The 15 public library cases prove the captured facts and application projection.
        - `git diff --check` passed. This slice changes captured Rust syntax and type projection, so its path comparisons concern Rust identifiers and spans only.

- work completed for 'R8-F1 source repairs and focused library verification' at 01:12:26

- starting the work on 'R8-F2 Rust module walks omit statically resolved placements' at 01:12:55
        - a target route that is statically established from captured source can be dropped before it contributes its consuming package, role, test identity, or limit.
        - staged baseline controls reproduced the flat inline override, cross-package target, and shared build-script descendant defects. Compiled Rust fixtures established the correct directory bases independently.
        - the shared `target/debug/deps` directory contained 1,589,839 entries when inspected. A name-only scan took 26.09 s. The forwarding build stalls predate this repair's placement changes. A fresh invocation-local Cargo target is available for final verification if the existing directory continues to stall.
        - Traced the captured inline path and gate facts through the content cache, Cargo target discovery, root visits, file-owner lookup, declaration roles, placement comparison and grouping, and the source and re-export limits. Both ordinary and build-script roots need the same directory resolver, including the pending flat-module name before the first conventional inline ancestor.
        - The placement comparison also needs manifest-scoped uncertainty. The schema exposes the consuming package name, while the internal manifest identity distinguishes two same-named packages and prevents unrelated target errors from masking additions or removals. Build-script routes contribute roles and limits without becoming ordinary test targets.
        - The package-local fallback for an unplaced file is only evidence about its owner. Known imports from another package take precedence over that fallback. A known placement previously established in another package can still be uncertain when that package's manifest or module walk is unreadable.
        - The exact public Nextest regression for the inline override first failed on the original analyzer with the helper assigned production instead of test. The baseline command was `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p change-detection --test l1 -E 'test(=test_identities::gated_module_under_inline_path_override)'`. The assertion ran in 0.124 s and Nextest returned 100.
        - Implemented one lazy placement index per captured side. It walks each distinct root once and projects its routes independently for every consuming ordinary target and build script. Each visit preserves its gate and whether the filename component remains deferred. All path joins continue to use slash-separated Git bytes. The shared Rust cache remains keyed by content across roots and sides.
        - Route identities compare the consuming manifest and package name before grouping report targets. Unreadable target evidence is scoped to that manifest. The owner-only unknown-path fallback applies when there is no proven ordinary or build route. The implementation leaves a test-gated build route visible as test-only with its conditional and build limits.
        - Added sibling coverage for a failed read on the alternate conventional path and for a shared ordinary crate root that is also a build-script descendant. The first must keep the former module placement uncertain without losing the stable target. The second must preserve forwarding syntax without assigning crate-root confidence to an alias that may bind outside the file.
        - Focused macOS verification passed 162 tests across the declared unit and public L1 binaries. Nextest reported 2.826 s of execution, 550 filtered tests, and a longest case of 0.832 s. The 1m 37s compilation succeeded, and binary discovery resumed after a startup pause. The command was `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p change-detection --lib --test l1 -E 'test(test_identities) | test(parse_sharing) | test(target_discovery) | test(cargo_module_walk) | test(cargo_unknown_module_paths) | test(cargo_circular_module_paths) | test(source_module_declarations) | test(source_test_identities) | test(source_build_script_and_cross_file_limits) | test(reexport)'`.
        - The selected tests assert both required and excluded outcomes for literal directory bases, side-local alias changes, build defaults and explicit paths, shared target roots, external and ownerless placements, manifest-scoped uncertainty, ambiguity, cycles, and forwarding confidence. The cross-package parse log retained exactly four distinct Rust inputs across two sides and three consuming roots or targets.
        - `git diff --check` and the whitespace check for the untracked test file passed. The implementation still resolves portable paths against captured Git bytes with the existing lexical join. It introduces no native path or filesystem comparison.

- work completed for 'R8-F2 Rust module walks omit statically resolved placements' at 01:26:20

- starting the work on 'R8-F3 Raw identifier spelling can change a Rust test identity' at 01:26:44
        - syntactically distinct spellings of the same Rust identifier are compared before the report establishes the declaration, module, test attribute, or gate identity.
        - staged baseline controls reported an added and removed test after an optional raw prefix edit, a removed test after changing `#[test]` to `#[r#test]`, and an extra production role after changing `#[cfg(test)]` to `#[r#cfg(r#test)]`. Compiled Rust controls list the same test identities for the optional spellings.
        - Swept lexical names through Tree Hugger capture, flags, and reference resolution, then through Cargo's conventional and explicit route lookup, inherited and in-file module components, declaration pairing and ambiguity, candidate grouping and uncertainty endpoints, and forwarding lookup. Tree Hugger already has a Rust identifier key for scopes. Reuse that key for Rust identifier decisions to keep raw-prefix handling and Unicode normalization consistent while preserving written declaration and forwarding evidence.
        - Also found written-name equality in the unresolved-reference and generated-code limit projections. Check those with separate public regressions. Runtime input limits scan source text heuristically, so their matching contract differs from comparisons of extracted identifiers.
        - Isolated Nextest baselines on the original analyzer each returned 100. The unresolved method hint lost the written declaration origin (0.159 s), the raw include lost its generated-code limit (0.151 s), an ancestor spelling-only edit created false forwarding effects (0.143 s), and two spellings yielded two candidates for one gated alias (0.116 s). Rustc separately compiled a raw include with a real input.
        - Fact pairing, route components, candidate labels, and name-based limit hints now share Tree Hugger's Rust lexical key. The key removes the raw prefix and applies the extractor's existing Unicode NFC normalization. Literal file paths and Cargo target names keep the captured spelling. A forwarding statement keeps its written path and exported alias as evidence, while the enclosing scope uses semantic identity for comparison.
        - The supplied test-input relation treats the producer's test labels as opaque data and never matches them against declaration candidates. The CLI counts candidates and serializes the report after the library groups by identity. These separate consumers need no name rewriting.
        - The first scoped Change Detection macOS run passed all 116 selected tests, with 614 filtered. Nextest took 3.073 s, and the longest selected case took 0.899 s. The wrapper-free, one-job command was `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p change-detection --lib --test l1 -E 'test(raw_identifier) | test(test_identities) | test(reexport) | test(declaration_spans)'`. It includes exact positive and negative checks for target identities, inherited and local names, raw attributes and gates, generated and unresolved limits, forwarding scopes, and duplicate aliases.
        - Two Rustc test-list probes printed the same `entrée::café` label for composed names and decomposed raw spellings. Added an exact L1 Change Detection check after the first run compiled, so the public Unicode pairing result has its own focused run.
        - The exact Unicode L1 test `test_identities::raw_identifier_unicode_spellings_share_the_semantic_candidate_label` passed in 0.123 s. Nextest reported one pass in 0.290 s with 730 filtered. The report uses the composed name for one paired candidate and preserves the raw, decomposed spelling in the declaration and its containment.
        - The OS path check found only portable Git-path lookup and captured UTF-8 identifier handling. The explicit filename fixture contains a literal `r#` spelling, and the Unicode fixture changes source names within one ordinary source file.
        - Focused Tree Hugger macOS verification passed all nine selected tests, with 3,091 filtered. Nextest took 0.227 s and the longest test took 0.038 s. The command was `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=1 cargo --color=never nextest run -p tree-hugger --lib --test l1 -E 'test(captured_rust) | test(raw_identifier)'`. The new capture regression passed in 0.036 s and checks preserved attribute spelling, exact flags, and gated module routes.
        - `git diff --check` passed. All additional tests are in existing declared L1 targets.

- work completed for 'R8-F3 Raw identifier spelling can change a Rust test identity' at 01:41:44

- starting the work on 'combined verification' at 01:42:10
        - advanced Change Detection's analyzer version from 3 to 4. All five report examples use schema version 1 and analyzer version 4. The comparison-identity test uses the new analyzer version.
        - checked the affected paths and test targets. Module lookup uses the existing slash-separated Git byte operations and introduces no host path comparison or native code. Fixtures use portable filenames, and the Unicode case changes source text in one ordinary file. The OS skill review found no notable native Windows risk requiring a rig run.
        - the first caller-skill publication was canceled with 143 because its Darkmatter build needed the Cargo lock while the focused Tree Hugger check held it. Publication will run after the focused builds.
        - the full macOS gates use a fresh invocation-local Cargo target with both wrappers disabled. This avoids the oversized shared dependency directory without modifying it.
        - the first isolated Change Detection lint run exited 1 on three copies of a Copy span written as clones in the forwarding projection. Removed those calls and reran before running the full tests.
        - the library lint then passed. The CLI lint returned 1 for an unnecessary closure in forwarding-label selection. Replaced it with `Option::and` and started the final lint run.
        - final `just lint` passed for the Change Detection library and CLI and the Tree Hugger library and CLI in the isolated target. No source formatting was run.
        - full Change Detection `just test` passed all 772 Level 1 cases with zero skipped. Nextest took 16.198 s. The validated JUnit report showed a maximum of 1.105 s with zero tests at or above 5.0 s. The previously unverified JSON/plain forwarding regression passed in 0.150 s.
        - the isolated Cargo target kept build outputs separate, while Nextest still wrote JUnit under the checkout's `target/nextest` store. Saved the exact Level 1 report for each run so the timings and test selections can be checked by area.
        - independent staged CLI controls passed for seven fixtures. They check exact old/new forwarding endpoints and confidence, the flat inline directory, the external consuming package and retained owner, the shared build descendant, and the spelling-only declaration, test attribute, and test gate edits.
        - at 01:49:29 the first full Tree Hugger run had stopped with exit 100 after 2,516 of 5,838 cases. The isolated `just test damaged_forwarding_syntax_is_limited_and_never_a_complete_negative` reproduced the failure in 0.023 s. The shared token traversal treated error nodes as trivia because Tree-sitter marks both as extra. This hid the tokens used by coverage checks to identify a damaged forward. The same traversal also reads written paths and macro tokens.
        - the next full Tree Hugger run passed the damaged-syntax and revision-55 cache-upgrade controls. It stopped with exit 100 after 5,458 of 5,838 tests because both CLI provenance goldens expected revision 55. Reproduced each failure alone with its `golden::` test-name filter. The fixture sweep found the previous stamped revision only in the JSON and JSONL goldens. Updating 94 stamped records in each preserves every other expected value.
        - the exact JSON and JSONL provenance tests passed in 1.383 s and 1.378 s after the fixture edits. A full Tree Hugger rerun then passed all 5,838 Level 1 cases with zero skipped. Nextest took 130.420 s. The validated maximum was 2.158 s, with zero tests at or above 5.0 s. The L1 run also verified the macro and malformed-syntax controls, the revision-55 cache upgrade, and both revision-56 provenance fixtures.

- work completed for 'R8-F1 Rust re-exports lose their evidence in the report' at 01:56:31


- work completed for 'combined verification' at 01:59:07

### Completion Report

- outcome **complete**. Elapsed 1h 21m 41s from the recorded start to 2026-11-29T01:59:07-08:00.
- parent findings `3 = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed`.
- instance and consumer rows `45 = 42 fixed + 3 clean`. No open finding or child IDs.
- verified repairs
        - `R8-F1` reports side-local Rust forwarding leaves, written visibility, and uncertainty through the existing schema. The JSON and plain reports show forwarding effects. A changed declaration can reach a same-file alias when the capture supports the binding. Tree Hugger revision 56 invalidates stale forwarding facts, preserves coverage for malformed statements, and stamps both CLI provenance fixtures.
        - `R8-F2` builds one lazy route index per captured side and walks each distinct root once. Literal inline directories, cross-package roots and modules, and build-script descendants contribute their verified target placements, roles, and limits. File ownership and consuming package identities remain independent. The parse-count test asserts the expected public facts as well as one parse per distinct content.
        - `R8-F3` uses Tree Hugger's canonical Rust identifier key for declarations, modules, test candidates, and identity-based evidence decisions. The raw-prefix and Unicode cases preserve the written declaration names and literal filenames. Recognized raw test and cfg attributes preserve eligibility, role, and limit decisions.
- changed files in this cycle
        - Change Detection library implementation and unit tests under `change-detection/lib/src/` include `cargo.rs`, `cargo/targets.rs`, `cargo/tests.rs`, `report.rs`, `side.rs`, `source.rs`, `source/compare.rs`, `source/compare/reexports.rs`, `source/facts.rs`, and `source/tests.rs`.
        - Change Detection public tests under `change-detection/lib/tests/l1/` include `declaration_spans.rs`, `main.rs`, `parse_sharing.rs`, `reexports.rs`, `root_interpretation.rs`, and `test_identities.rs`. The CLI changes are `change-detection/cli/src/render.rs` and `change-detection/cli/tests/l1/loaders.rs`.
        - Tree Hugger implementation under `tree-hugger/lib/src/` includes `analysis/name_identity.rs`, `analysis/reexports/rust.rs`, `file/captured.rs`, `file/extract/flags.rs`, `file/mod.rs`, and `lib.rs`. Public extraction tests are `tree-hugger/lib/tests/l1/captured_rust.rs` and `symbols_reexports_rust.rs`. The cache and provenance checks use `tree-hugger/cli/tests/symbols/cache_upgrade.rs` and the `symbols.json` and `symbols.jsonl` goldens under `tree-hugger/cli/tests/fixtures/golden/`.
        - Documentation and skills include `change-detection/README.md`, `change-detection/docs/cli.md`, `change-detection/docs/overview.md`, `change-detection/docs/report.md`, and `change-detection/docs/use-skills/use-change-detection/SKILL.md`. Tree Hugger updates cover `tree-hugger/lib/README.md`, `tree-hugger/docs/library.md`, and `tree-hugger/docs/reexports.md`. Repo skills changed in `.claude/skills/change-detection/SKILL.md`, `.claude/skills/tree-hugger/api-reference.md`, and `.claude/skills/tree-hugger/testing.md`.
        - Cycle records are `review-8.md` and `log.md` in this feature directory.
- final verification on macOS
        - `just test` in `change-detection/` passed all 772 Level 1 cases against the final extractor in 16.347 s of Nextest time. Zero skipped or at or above 5.0 s. Maximum 1.068 s. This covers all three findings, JSON and plain forwarding output, and comparison identity with analyzer version 4.
        - `just test` in `tree-hugger/` passed all 5,838 Level 1 cases in 130.420 s of Nextest time. Zero skipped or at or above 5.0 s. Maximum 2.158 s. This covers the forwarding and raw attribute producers, the cache-refresh regression, and the revision-56 JSON and JSONL goldens.
        - Both area `just lint` invocations passed after the final source and fixture changes. `just check-tier-coverage change-detection tree-hugger` found zero stranded tests. The repaired behaviors use captured bytes and hermetic API and CLI checks at Level 1.
        - Final area gates used invocation-local `RUSTC_WRAPPER="" RUSTC_WORKSPACE_WRAPPER="" CARGO_BUILD_JOBS=4` and a fresh `CARGO_TARGET_DIR` after the shared-directory stalls. The explicit slow-test recording of the saved JUnit reports confirmed zero cases at or above 5.0 s in both areas.
        - Seven independent staged CLI fixtures passed against the final binary. Compiler controls checked inline path resolution, raw attributes and test identity, and edition-sensitive and Unicode spellings.
        - `KACHE_DISABLED=1 just publish-skills` passed. The bundled schema matches its source byte-for-byte. All five documentation examples parse with schema version 1 and analyzer version 4. `git diff --check` and the new-file whitespace checks passed.
        - The OS skill check found portable Git-path joins and captured Rust syntax throughout. The change adds no native path or OS-specific behavior and did not require a Windows rig run.
- No deferred performance measurement or author decision items.

## Implementation of Review Findings #9

> **started at:** 2026-11-29T02:08:38-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-9.md'
- this is iteration 9 of the review-to-implement cycle
- verified the review's `implemented` flag was already `false` before repairs began
- the review records no blockers or author rulings. The spec's captured-input boundary and plan rule 11 authorize the repair.

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R9-F1 | Finding Cargo placements runs full Rust analysis on unchanged source. Recover the reviewed committed comparison's performance while preserving report facts. | fixed | Both all-root placement readers use syntax only. Changed-source comparisons reuse their trees for detail. All 12 instance rows are verified, the committed report matches byte for byte, and both full Level 1 and lint gates plus tier coverage pass. |
| R9-F1.1 | Ordinary target roots and descendants use literal module syntax and gates. Unchanged placement-only files avoid detailed extraction. | fixed | The independent-tree L1 fixture lists both ordinary texts among the six syntax parses and neither among the two detailed analyses. It reports exactly the edited function and added test, both in the focused package. |
| R9-F1.2 | Build-script roots and descendants use the same placement reader and preserve reached changes' build evidence and limits. | fixed | The independent-tree fixture lists both build texts for syntax only and produces no build limit for its unrelated edit. The shared-root fixture verifies the reached file has the conditional and build-script limits on both sides. |
| R9-F1.3 | One syntax parse per distinct text across sides, roots, and files. Full facts only for changed texts. Preserve side-local roles and limits across shared placements. | fixed | The shared-root fixture records exactly four texts for syntax and two for detail. Tree Hugger counters independently match both totals. The two exact consuming targets share the `shared` module label and the helper has production and test roles. |
| R9-F1.4 | Detailed changed declarations and test candidates remain available. Independent test targets can import changed source across packages. | clean | L1 checks the exact comparison facets of a body edit, both cross-package test candidates and their target kinds and names, and the absence of unrelated candidates. |
| R9-F1.5 | Configuration-only analysis leaves the lazy Rust index idle. Independent content loaders keep their results. | clean | The JSON-only fixture has real library and build roots and records zero Rust work plus the exact changed key. The manifest/document fixture records one parse per loader input and one expected documentation match. |
| R9-F1.6 | Tree Hugger's syntax-only projection and detailed capture agree on literal modules, ancestry, gates, and recovered declarations. | fixed | The captured Rust tests assert exact gates and literal paths, one recovered module with its written span, no module from macro tokens, and rejection of non-Rust. Actual counters show zero query or parser work for projection on the existing tree. |
| R9-F1.7 | An unchanged alias can seed a later changed file's detailed analysis by content, and exact renames retain both path identities. | fixed | The unchanged-alias fixture records each of four distinct texts once for syntax and detail and excludes observations for the alias path. The exact-rename fixture has one detailed extraction and retains both paths and their test identities. |
| R9-F1.8 | A changed Rust file without a proven placement still gets detailed facts and the appropriate target limit. | clean | The unchanged-alias fixture reports `detached` as modified at its own path with separate old/new `target_unknown` limits and no contributed test candidate. |
| R9-F1.9 | Mixed-domain renames reserve Rust detail for the applicable side and preserve the independent reader's result. | clean | The into/from-disabled rename checks the exact Rust-side test candidate and two syntax texts, with only the moved Rust text receiving detail. Other renamed config and Markdown cases pass in the same focused run. |
| R9-F1.10 | The committed CLI comparison preserves the entire prior version 4 report while eliminating the measured extraction overhead. | fixed | Two repaired dev-profile runs took 60.19 s and 59.34 s, against 115.95 s and 114.07 s. Peak footprint fell from 1,783 MiB to 520–533 MiB. All four JSON outputs matched byte for byte. The broader syntax search accounts for most remaining time. |
| R9-F1.11 | A changed private declaration in a file with an out-of-line module retains its cross-file limit. A module-free file does not gain that limit. | fixed | The detailed projection supplies module presence to the existing limit decision. Its L1 regression asserts an exact both-sides limit on the private root declaration and no such limit for the detached private declaration. |
| R9-F1.12 | Invalid UTF-8 and unreadable roots or alternate modules preserve their own limits and the placements established from readable inputs. | clean | The source unit tests assert the invalid byte result and exact path/side file-level limit. The public unreadable-root and alternate-module fixtures preserve a stable target while locating uncertainty at the failed visit. |

### Repair Progress

- starting the work on 'R9-F1 Finding Cargo placements runs full Rust analysis on unchanged source' at 02:09:10
        - A reader that needs only literal module placements computes and retains the detailed facts intended for declaration comparison.
        - The recurrence sweep includes ordinary and build roots, changed and unchanged descendants, shared text and cache promotion, cross-package targets, and the entry points into independent readers.
        - The reader sweep found one all-root module index feeding both ordinary and build routes, one placement cache entry point, and one detailed comparison entry point. Configuration, Cargo TOML, and Markdown retain their separate readers. The exact-rename caller also shares content across old and new names. The test recorder previously counted a single combined operation.
        - Keep module projection in Tree Hugger and reuse it from detailed capture. Key the request cache on the existing captured blob digest and retain trees for content eligible for detailed comparison. This lets unchanged files that share changed bytes seed the same cache entry while placement-only files release their trees after projection. Retaining every tree would trade extraction memory for syntax-tree memory across the full walk.
        - The additional checks cover module projection parity in Tree Hugger, cache eligibility based on bytes across old and new file names, detailed comparison of an unplaced Rust path, and invalid inputs at the shared boundary.
        - The first focused build exposed one additional downstream consumer. The changed-declaration comparison uses the presence of an out-of-line module to emit a cross-file reference limit for private declarations a child could name. It now reads a boolean from the detailed projection. The public alias fixture checks that the private root edit gets the limit on both sides and the equally private unplaced edit does not.
        - Tree Hugger's module-only projection now shares the parser and module traversal with the detailed API. The projection parity fixtures check literal, nested and raw gates, retained recovery spans, and exclusion of macro tokens. Its process-wide work counters show zero parser or query work after the tree already exists. The full call then runs one declaration, reference, and re-export query without a second parse.
        - The public Change Detection tests compare actual Tree Hugger parser and query counters to exact byte logs. An independent ordinary library and build script each reach an unchanged descendant without full extraction, while the focused edit reports exactly its two declarations and one library test. A cross-package test target sharing its root with a build script keeps both consuming target identities, roles, and both side-local limits while only the changed texts run queries.
        - The configuration-only control and the manifest/document control both record zero Rust work and assert their expected changed config key and documentation matches. The alias fixture proves that an unmodified path may seed a changed path's analysis from identical bytes while neither borrowing its placement nor gaining a declaration observation. Exact Rust renames and moves into or out of the Rust domain retain the expected detailed work and side-local results.
        - The first focused run exposed a test assumption about combining Cargo's separate old/new limits. The corrected oracle asserts the two side-specific entries and passed alone in 0.159 s. The final focused run passed 121 Change Detection tests in 3.105 s (maximum 0.914 s) and 10 Tree Hugger tests in 0.234 s (maximum 0.040 s). Both used their declared L1 binaries. Diff and new-file whitespace checks passed.
        - Independently inspected the focused logs and all changed call sites. The syntax-only projection and both detailed inputs use the same captured-text identity. Source, Cargo, configuration, and documentation consumers retain their existing report boundaries.
        - Built the production CLI in the dev profile and ran the review's committed comparison. It took 60.19 s with a 520 MiB peak footprint, and the JSON matched both pre-repair version 4 runs byte for byte. Those runs took 115.95 s and 114.07 s. The first footprint was 1,783 MiB.
        - A temporary instrumented binary measured 6,227 distinct texts in the all-root scan, with 33.87 s spent constructing syntax trees and 9.05 s projecting modules. It also produced byte-identical JSON. The older 10.07 s version 3 comparison used the narrower placement search. The repair retains all-root discovery, which is required for cross-package and build-script routes. The instrumentation was removed and the restored source was verified before rebuilding.
        - The final uninstrumented build repeated the committed run in 59.34 s with a 533 MiB footprint and the same JSON. Five staged CLI variants matched their independently stated expected changed paths, declaration counts, and target and module identities.
        - Stopped the macOS process sampler when it produced no output. The temporary in-process timing replaced it and completed, so performance evidence required no deferral.
        - The final Change Detection `just test` passed 775 Level 1 tests in 16.274 s of Nextest time. The saved JUnit report matches those results with zero skips and zero tests at or above 5 s. The longest test took 1.189 s.

- work completed for 'R9-F1 Finding Cargo placements runs full Rust analysis on unchanged source' at 02:30:27

### Completion Report

- Outcome **complete**. Elapsed duration 21 min 49 s.
- Parent findings count: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Instance rows: 12 total = 7 fixed + 5 clean. Every row has verification evidence. There are no open finding or instance IDs.
- R9-F1 now walks ordinary targets and build scripts using literal module syntax, keeping trees only for content eligible for detailed comparison. The shared byte identity keeps one syntax parse per distinct text. Cross-package placement, declaration detail, roles, and limits have exact positive and negative controls.
- Changed files
        - Change Detection source under `change-detection/lib/src/` includes `lib.rs`, `source.rs`, `source/compare.rs`, `source/facts.rs`, and `source/tests.rs`. Public regressions under `change-detection/lib/tests/l1/` include `parse_sharing.rs`, `rename_routing.rs`, and `test_identities.rs`.
        - Tree Hugger changes include `tree-hugger/lib/src/file/captured.rs` and `tree-hugger/lib/tests/l1/captured_rust.rs`.
        - Documentation and skills include `change-detection/docs/overview.md`, `change-detection/docs/dependencies.md`, `tree-hugger/lib/README.md`, `tree-hugger/docs/library.md`, `.claude/skills/change-detection/SKILL.md`, and `.claude/skills/tree-hugger/api-reference.md`.
        - Iteration records are `log.md` and `review-9.md`.
- Final verification on macOS
        - The focused Nextest regressions passed 121 Change Detection cases and 10 Tree Hugger cases. Exact byte logs and Tree Hugger work-counter deltas verify R9-F1.1–.9 and .11–.12, including the recovery and invalid-input paths.
        - `cargo --color=never build -p change-detection-cli --bin change` passed. The dev-profile `change repo --base '75c6281ee^' --head 75c6281ee --json` command took 60.19 s and 59.34 s, with peak footprints of 520 and 533 MiB. The two pre-repair runs took 115.95 s and 114.07 s, and the first peaked at 1,783 MiB. Both repaired runs matched both pre-repair version 4 JSON reports byte for byte, covering R9-F1.10. Five staged variants matched their expected changed paths, declaration counts, and placements.
        - `just test` in `change-detection/` passed 775 Level 1 cases in 16.274 s of Nextest time, with zero skips. The maximum was 1.189 s. `just test` in `tree-hugger/` passed 5,839 Level 1 cases in 131.049 s, with zero skips. The maximum was 2.214 s. The saved JUnit reports and the slow-test recorder confirmed zero cases at or above 5 s in either suite.
        - `just lint` in both areas passed. `just check-tier-coverage change-detection tree-hugger` found zero stranded tests. The changed behavior has Level 1 coverage through captured Git fixtures and public extractor and CLI results. The scope uses portable Git paths and captured syntax, so the conditional Windows rig check was unnecessary.
        - Both final area gates used the same alternate Cargo target with the wrappers disabled and four build jobs. `git diff --check` and whitespace validation of the untracked cycle files passed.
- All performance measurements completed. The review required no author decisions.

## Implementation of Review Findings #10

> **started at:** 2026-11-29T11:36:26-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-10.md'
- this is iteration 10 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- an earlier, unlogged attempt at this cycle left three commits on the branch (`ea646bf22` fix, `1e533dc1c` docs, `0404e0247` tests); this run treats them as unverified and checks each ledger row against them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R10-F1 | Markdown body size can hide valid documentation effects | fixed | every child below verified; one sibling regression found and fixed (R10-F1.10), one retention gap in the earlier commit closed (R10-F1.5/.6) |
| R10-F1.1 | Worktree: unchanged large `guide.md` naming the edited manifest → one guide effect per side, full-byte identity kept | fixed | `document_headers::document_header_large_body_keeps_effects_in_every_mode` (worktree arm: old and new guide effects, no documentation limit except the overflow control) |
| R10-F1.2 | Staged and committed: same guide → two effects per mode from the captured header, shared across identical sides | fixed | same test, staged and commits arms; the identical sides are parsed once (three documentation inputs for three distinct documents) |
| R10-F1.3 | Body-only shortening edit, commits in both directions, keeps the file edit and matches on each side | fixed | `document_header_body_only_edit_matches_on_both_sides` (both directions: `content_changed`, `markdown_frontmatter` row, effects on both sides, no guide limit); `document_header_body_only_edit_in_local_modes` adds worktree and staged |
| R10-F1.4 | Deleted manifest still named by the unchanged large guide → old-side candidate from both documents | fixed | `document_header_large_body_matches_a_deleted_target_in_every_mode` (old-side effects for `guide.md` and `short.md` in all three modes, no documentation limit) |
| R10-F1.5 | Worktree retention below 8 MiB: keep only the bytes that establish frontmatter after hashing | fixed | 24 documents (92,041,200 bytes in total) peaked at 12.2 MiB, against 100.4 MiB in the review and 61.0 MiB after the earlier commit; with 48 documents (184 MB) the peak is 12.8 MiB, so the footprint stays nearly flat for the measured multi-megabyte guides. Short controls peak at 4.4 MiB. The body of a document smaller than the header window still stays in the snapshot. |
| R10-F1.6 | Staged and committed retention below 8 MiB: retain and share bounded header data | fixed | 24 documents: 8.2 MiB staged and 8.2 MiB commits, against 100.3 and 100.2 MiB in the review (32.8 and 32.7 MiB after the earlier commit); 48 documents: 8.3 and 8.3 MiB; short bodies 4.0–4.2 MiB. `document_header_large_body_keeps_effects_in_every_mode` asserts the documentation input is exactly the 41-byte header for the large guide. |
| R10-F1.7 | Loader, file comparison and CLI projections: short header, invalid UTF-8 after a complete fence, header over 1 MiB, manifest edit; JSON and plain agree | fixed | `change-detection-cli` `loaders::loaders_markdown_body_size_never_hides_a_candidate_in_json_and_plain` (JSON and plain list old and new candidates for the large, invalid-body and short documents; overflow is a `documentation` limit at 1:1 in both outputs; no value leaks; exit 0); library overflow control in the first `document_headers` test |
| R10-F1.8 | Independent data and Rust readers keep full content and limits | clean | snapshot `read` is unchanged for non-Markdown paths (`retention` returns `Full` for changed files and data inputs); the full 785-test suite passes, including the config, Cargo, lockfile and parse-sharing suites |
| R10-F1.9 | Cross-domain exact rename of the large guide in all three modes → rename kept, old Markdown effect produced | fixed | `document_header_large_markdown_rename_across_domains_in_every_mode` covers both directions (`guide.md` ↔ `guide.md.disabled`) × worktree, staged and commits: the rename row exists, the effect is on the Markdown side, there is no documentation limit, and inputs stay within the bound. It replaces the earlier commit's commits-only test. |
| R10-F1.10 | Sweep: other full readers of a `.md` path (Rust module discovery through `#[path = "x.md"]`) | fixed | the earlier commit kept only a header for every worktree Markdown path, so module discovery reported `analysis_limit_reached` on `notes.md` and lost `module_path`; reproduced by `document_header_rust_module_at_markdown_path_is_read_whole` before the repair. A header holding the whole document now serves full reads; the test passes in worktree and commits modes. A `.md` module longer than 1 MiB + 4 KiB is a documented worktree limit in `docs/report.md`. |
| R10-F1.11 | Sweep: kept header must read exactly as the whole window for every fence shape | fixed | `documentation::tests::documentation_kept_header_reads_like_the_whole_window`: LF, CRLF, BOM, lone CR, malformed YAML, no frontmatter, two-dash lines, invalid UTF-8 first and after the fence, a near-miss `----` fence, and an unclosed fence. Each has equal `DocFacts` and an exact kept length. |
| R10-F1.12 | Comparison identity binding for newly readable root-sensitive declarations | fixed | `root_interpretation_native_backslash_after_large_body_binds_platform_outcome` (committed and worktree: the large-body guide's `src\lib.rs` entry binds the platform interpretation into `comparison_id`; before the repair the document was unreadable and unbound) |
| R10-F1.13 | Size-limit guidance describes the Markdown input boundary | fixed | `change-detection/docs/report.md`, `docs/overview.md` (earlier commit, rechecked) plus the new `#[path]` sentence; `.claude/skills/change-detection/SKILL.md` invariant updated for `header_len` |

### Progress

- starting the work on 'R10-F1 Markdown body size can hide valid documentation effects' at 11:37:10
        - defect class: an analysis that answers a header-only question takes its work, retained bytes or results from the size of content it never interprets
        - checked the earlier unlogged commits `ea646bf22`, `1e533dc1c` and `0404e0247`: header-only capture in both capture paths, a shared `DocumentHeader` with a cut-versus-end-of-file flag, header reads in changed-row dispatch and the matcher, analyzer version 5; their tests covered R10-F1.1–.3 and commits-mode R10-F1.9
        - swept every `Snapshot::read` caller: `lib.rs` dispatch, `cargo.rs` manifests, `cargo/targets.rs` module discovery, and the documentation matcher. Module discovery can read a `.md` path through `#[path]`; reproduced the resulting worktree regression and fixed it in `GitSnapshot::read`
        - added public tests for R10-F1.3 (local modes), .4, .9 (all modes and both directions) and .12, plus the CLI projection for R10-F1.7
        - repeated the review's 24-document measurement: the earlier commit still retained the whole 1 MiB + 4 KiB window per large document (footprint grew about 1 MiB per document: 61.0 → 110.2 MiB worktree, 32.8 → 57.4 MiB staged from 24 to 48 documents)
        - added `documentation::header_len`, which uses the reader's own fence grammar (`biscuit_file::frontmatter::extract_frontmatter_block`), so documents past the bound keep only their decisive prefix; documents within the bound stay whole so `#[path]` reads keep working
        - decision: keep whole documents up to the header bound instead of always cutting. Always cutting would save at most 1 MiB per small document, but it would turn every `#[path]` `.md` module into a worktree limit; the bound already caps what any one document can retain. This is recorded here only; it is not an author item
- work completed for 'R10-F1 Markdown body size can hide valid documentation effects' at 12:12:30

### Completion Report

- Outcome **complete**. Elapsed duration 36 min 4 s.
- Parent findings count: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Instance rows: 13 total = 12 fixed + 1 clean. Every row has verification evidence. No finding or instance ID is open.
- R10-F1: the documentation matcher reads bounded frontmatter in all three modes, including exact renames and old-side-only targets. Capture hashes all bytes for identity, keeps the decisive prefix for documents beyond the header window, and keeps shorter documents whole. A cross-extension rename whose other path exceeds the full-file bound can still have a Markdown effect and a `file_level` row.
- Changed files
        - Source: `change-detection/lib/src/capture/snapshot.rs`, `change-detection/lib/src/side.rs`, `change-detection/lib/src/documentation.rs`, `change-detection/lib/src/documentation/frontmatter.rs` (this run), on top of the earlier commit's `capture.rs`, `capture/worktree.rs`, `lib.rs` and `report.rs`
        - Tests: `change-detection/lib/src/documentation/tests.rs`, `change-detection/lib/tests/l1/document_headers.rs`, `change-detection/lib/tests/l1/root_interpretation.rs`, `change-detection/cli/tests/l1/loaders.rs`
        - Docs and skills: `change-detection/docs/report.md`, `.claude/skills/change-detection/SKILL.md` (and the earlier commit's `docs/overview.md`)
        - Iteration records: `log.md`, `review-10.md`
- Final verification on macOS
        - `just test` in `change-detection/` passed 785 L1 tests (19.590 s of nextest time), zero skipped, none at or above 5 s; load average 10.9 on 10 cores. Verifies R10-F1.1–.4, .7–.12.
        - `just lint` in `change-detection/` exited 0 with no warnings. `just check-tier-coverage change-detection` reported zero stranded tests. `git diff --check` passed.
        - Dev-profile `change` CLI footprint (`/usr/bin/time -l`) for 24 and 48 documents of about 3.8 MB each with unchanged headers, in worktree, staged and commits modes, is recorded in R10-F1.5 and .6. Every run had the expected 48 or 96 effects, zero documentation limits, and outcome `completed`.
        - Tree Hugger was not touched. The changes are byte-level frontmatter handling with no path or OS-specific code, so the conditional Windows cross-check was not needed.
- All performance measurements completed. The review required no author decisions.


### Record correction 2026-11-29, review 11

The review 10 completion report said capture kept only the reader's prefix
and implied every exact rename reflected successful header analysis in its
file row. The worktree ledger also generalized its memory result to all
document counts. The captured input is trimmed only when it exceeds the
header window. I reran the dev-profile CLI on 48 unchanged guides with
short headers and roughly 947 KiB bodies. It reported 96 documentation
effects and peaked at 99.3 MiB in worktree mode, 50.7 MiB staged, and
50.6 MiB in commits mode. The same guides with doubled bodies peaked at
10.4, 8.5, and 6.4 MiB. Renaming a large guide between `guide.md` and
`guide.md.disabled` preserved the Markdown effect in all three modes and
returned a `file_level` row with the size limit on the other path. The public retention fixture asserts against its 41-byte header
constant in all three modes. The ledger previously called it 37 bytes. The
recorded multi-megabyte measurements still stand.
[Review 11 verification](review-11.md#previous-finding-verification)

## Implementation of Review Findings #11

> **started at:** 2026-11-29T12:21:43-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-11.md'
- this is iteration 11 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-10 repair is uncommitted in the working tree; this run builds on it

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R10-F1 | Markdown body size can hide valid documentation effects (remaining: below-cutoff retention and guidance) | fixed | every child below verified by the repair; below-cutoff guides with a completed frontmatter envelope keep only the decisive header in all three modes. Review 12 found a remaining error in the full-read guidance. |
| R10-F1.5 | Worktree retention: ordinary guides below the header cutoff keep only the decisive header; raw identity and the Rust-module full read survive | fixed | `document_header_guides_below_the_bound_keep_only_the_header` (committed-unchanged, disk-modified, untracked ~256 KiB guides: worktree input is exactly the 41-byte header, five effects); dev-profile peak footprint worktree 24 × ~947 KiB 50.7 → 5.5 MiB, 48 × ~947 KiB 99.3 → 5.7 MiB, 96 effects |
| R10-F1.6 | Staged and committed object cache: below-cutoff ordinary guides share the bounded view, not the whole body | fixed | same test, staged and commits arms; peak footprint staged/commits 24 guides 28.0/28.0 → 6.0/6.1 MiB, 48 guides 50.7/50.6 → 6.5/6.5 MiB; large-body 48 × ~3.8 MiB 12.9/8.8/8.7 → 9.1/9.6/9.4 (repeat 8.7/9.5/9.4), within fixture noise on an untouched over-cutoff path |
| R10-F1.8 | Other full readers and shared object IDs keep full reads where their own path needs them | clean | `retain_header` is `or_insert`, so a `Full` entry for a blob also named by a full reader is never downgraded; `ObjectCache::read` reloads a header-only entry; all 7 `parse_sharing` tests pass (one expectation narrowed to the header-only input); 75c6281ee committed sample: 58.03 s, 387.1 MiB peak, 1,077,345 JSON bytes (review: 60.03 s, 504.1 MiB, same size) |
| R10-F1.10 | Rust module at a `.md` path keeps its placement in all modes (and the documented worktree limit past the bound) | fixed | `document_header_rust_module_at_markdown_path_is_read_whole` (worktree, staged, commits; worktree full read now reloads the pinned blob), `document_header_disk_only_rust_module_at_markdown_path_is_read_whole`, `document_header_disk_only_frontmatter_at_module_path_is_a_limit` (disk-only `.md` with a completed envelope behind `#[path]` → located `analysis_limit_reached` instead of parsing Markdown as Rust) |
| R10-F1.11 | Envelope reader, changed-row header view, and matcher keep prefix semantics and located limits | clean | `documentation_kept_header_reads_like_the_whole_window` now runs all 11 fence shapes above and below the window: kept length, `complete`, `of_unpinned`, and `DocFacts` equal to reading the whole file |
| R10-F1.13 | Overview, report and repo skill describe the bounded view, transient identity read, and full-read exception accurately | fixed | `docs/overview.md` (identity read of every byte, only frontmatter kept, Rust-module exception), `docs/report.md` Limits and diagnostics (full-read table by byte source) and `#files` (unreadable-side routing), `.claude/skills/change-detection/SKILL.md` Invariants; doc comments on `DocumentHeader`, `Snapshot::read`, `header_len`, `Kept::Header`, `Source::Header` |
| R11-F1 | A size limit on one rename path hides successful analysis on the other | fixed | every child below verified; per-side readability in `assemble` |
| R11-F1.1 | `guide.md` ↔ `guide.md.disabled` / `guide.txt` with oversized body → row `markdown_frontmatter`, side limit kept | fixed | `document_header_large_markdown_rename_across_domains_in_every_mode` (extended to assert `markdown_frontmatter`) and `document_header_large_rename_to_text`: both directions × three modes, rename row, side-specific size limit, effect on the Markdown side; each fails with the old guard restored |
| R11-F1.2 | Same move through `.py` and `.rs` → Markdown label, limit kept, no invented source observations | fixed | `document_header_large_rename_to_python`, `document_header_large_rename_to_rust`: Markdown label, limit on the oversized path, no declarations or test changes from it |
| R11-F1.3 | Same move through `.json`, `.toml`, `.yml`, `Cargo.toml`, `Cargo.lock` → Markdown label, scoped limits, no config/dependency observations | fixed | `document_header_large_rename_to_{json,toml,yaml,cargo_manifest,cargo_lock}`: Markdown label, no config, dependency or lockfile observations from the oversized path; Cargo manifest discovery runs before the row loop and is unchanged |
| R11-F1.4 | Controls: large `guide.md` ↔ `moved.md`, short `.disabled` move, large `.rs` ↔ `.json` keep current outcomes | clean | `document_header_rename_controls_keep_their_labels` (large `.md` ↔ `.md`, short `.md` ↔ `.md.disabled`, large `.rs` ↔ `.json` → `file_level` with both limits) and `document_header_same_domain_unreadable_side_keeps_file_level` (large → small `config.json`: `file_level`, size limit, no config changes) |
| R11-F1.5 | Matcher and plain/JSON projections: effect and limit on the correct side, JSON row label asserted publicly | fixed | `change-detection-cli` `loaders_large_markdown_rename_across_domains_keeps_its_label_in_json_and_plain`: JSON row `markdown_frontmatter` with the limit on the other side; plain output keeps the effect and `analysis_limit_reached in capture` |

### Progress

- starting the work on 'R10-F1 Markdown body size can hide valid documentation effects (below-cutoff retention)' at 12:23:05
        - **Defect class:** capture retains a document's body for a header-only decision because a rarer consumer might need full bytes.
        - **Sibling sites swept:** `DocumentHeader::of`/`of_vec` (object cache `read_header` from a `Full` entry, `digest_objects` for `Retain::Header` and oversized `Retain::Full`), worktree `capture_leaf` (`Kept::Header`), worktree source mapping in `capture.rs`, `GitSnapshot::read`/`read_header`, `MemorySnapshot::read_header`, the changed-row reader in `lib.rs` (Markdown sides read only through `read_header`; cross-domain renames run each side in its own domain, so header bytes never reach another analyzer), `cargo/targets.rs` module discovery (the only full reader of a Markdown path), and `documentation::match_documents`. No other site keeps Markdown bodies.
        - **Decision, pinned bytes:** `DocumentHeader::of`/`of_vec` now always trim to `header_len`, and `complete` is exactly `kept == len`. A worktree Markdown file whose oid Git knows is trimmed the same way, seeded into the shared `ObjectCache` with `retain_header`, and mapped to `Source::Object`; a full read reloads the pinned blob through the existing `ObjectCache::read`. Alternatives considered: a new `Kept` variant (rejected: the `known` guard at the mapping site is enough) and keeping `Source::Header` for known bytes (rejected: a full read would then report `TooLarge` for a valid committed module).
        - **Decision, disk-only bytes:** new `DocumentHeader::of_unpinned` keeps a document within `MAX_DOCUMENT_HEADER_BYTES` whole only when `header_len` is 0 (no leading fence, so it may be Rust source); a completed envelope is trimmed, an undecided one is already the whole file, and longer documents keep today's prefix. Alternative considered: re-reading the disk for a full read (rejected: live worktree rereads break side pinning). Cargo-script `---` frontmatter is only valid at a script's crate root, never in a `#[path]` module, so no valid module is trimmed.
        - **Decision, module route to trimmed disk-only frontmatter:** `Snapshot::read` returns `TooLarge`, so module discovery reports `analysis_limit_reached` for that file on the new side and marks the map incomplete. Before, the whole Markdown text was parsed as Rust and Tree Hugger's error recovery could silently yield no or invented module declarations; the limit is the more honest result. Documented in `docs/report.md`.
        - **Side effect (reported change):** a committed `.md` module unchanged in the worktree can now be read from its blob up to the 8 MiB full-file analysis bound. Worktree-only bytes still have the lower header-window capture bound. `ANALYZER_VERSION` 5 → 6 and the report examples updated.
        - **Tests added/updated:** `document_header_guides_below_the_bound_keep_only_the_header` (committed-unchanged, disk-modified, and untracked ~256 KiB guides; documentation inputs are exactly the 41-byte header in worktree, staged, and commits modes; five effects each); `document_header_disk_only_rust_module_at_markdown_path_is_read_whole`; `document_header_disk_only_frontmatter_at_module_path_is_a_limit`; `document_header_rust_module_at_markdown_path_is_read_whole` extended to staged mode (worktree now proves the blob reload); unit `documentation_kept_header_reads_like_the_whole_window` extended to all 11 fence shapes below the window (kept length, `complete`, equal `DocFacts` against the whole file, and `of_unpinned`); `parse_manifest_and_document_readers_share_one_parse_across_sides` now expects the header-only input.
        - **Docs:** `docs/overview.md` size-bound bullet (identity read, frontmatter kept, Rust-module exception), `docs/report.md` Limits and diagnostics (full-read table by byte source), `.claude/skills/change-detection/SKILL.md` Invariants, and doc comments on `DocumentHeader`, `Snapshot::read`, `MAX_DOCUMENT_HEADER_BYTES`, `header_len`, `Kept::Header`, `Source::Header`, and the `GitSnapshot::read` arm.
        - **Measurements** (dev-profile `change repo … --json`, macOS `/usr/bin/time -l` peak footprint MiB, worktree/staged/commits; fixture in a temp dir, one edited `pkg/Cargo.toml`, unique bodies): 24 guides ~947 KiB before 50.7/28.0/28.0, after 5.5/6.0/6.1 (48 effects); 48 guides ~947 KiB before 99.3/50.7/50.6, after 5.7/6.5/6.5 (96 effects); 48 guides ~3.8 MiB before 12.9/8.8/8.7, after 9.1/9.6/9.4 and on a repeat 8.7/9.5/9.4 (96 effects); 48 41-byte controls after 4.3/5.2/5.1 (review: 4.5/4.1/3.9). All runs `completed`. The before figures are the review's (its body was the CI guide; these bodies are generated) and were not re-measured on this host. The object-backed large-body runs sit about 0.7 MiB above the review's on a path whose retention this change does not alter (over-cutoff blobs were already trimmed), and the 41-byte staged/commits controls are about 1 MiB above too, so the offset is attributed to the fixture and host, not retention.
- work completed for 'R10-F1 Markdown body size can hide valid documentation effects (below-cutoff retention)' at 12:44:10
- starting the work on 'R11-F1 A size limit on one rename path hides successful analysis on the other' at 12:44:10
        - **Defect class:** one endpoint's optional analysis limit is used as a reason to skip routing a readable endpoint in a different analysis domain.
        - **Fix:** `assemble` (`lib/src/lib.rs`) tracks readability per side. A `TooLarge` or failed read on one side skips the row only when both endpoints are blobs whose paths classify into the same domain (no one-sided diff, so the uncertainty stays). Across domains the unreadable side keeps its located limit or diagnostic, contributes no input, and each readable side runs alone in its own domain; the label follows the existing `new_analysis.or(old_analysis)` rule.
        - **Sibling sites swept:** lockfile comparison (`lock_old`/`lock_new` are drawn from the per-side inputs, which are `None` for an unreadable side, so no lock rows come from it); Cargo manifest discovery (`CargoSide::read` reads manifests through the snapshot before the per-file loop and is unchanged, so its own uncertainty for an oversized `Cargo.toml` is untouched); unsupported-language/format branches (they add `unsupported_*` only for sides that have an input, so an unreadable side reports only its size limit and a readable unsupported peer reports its own `unsupported_*` on its own side, with no double report per side); `file.analysis` is written only here (`capture/rows.rs` seeds `file_level`); `documentation::match_documents` reads headers independently and is unchanged. Read errors: the `Err` arm sets the same per-side flag, so it routes identically. A worktree capture failure (`CaptureHooks::fail_reads`) drops the leaf from the side before rows are built, so it never reaches this arm as one end of a rename; the remaining `Err` source is a Git object read failure, which no existing hook can inject, so it is covered by the shared code path rather than a fixture.
        - **Decisions:** same-domain detection uses the path classification of both blob endpoints rather than of the readable inputs (alternative: compare only readable inputs' domains, rejected because an unreadable same-domain peer would then look cross-domain and produce a one-sided diff). A readable cross-domain side now runs even when its peer is unreadable, which for a non-Markdown readable side (for example small `.py` with an oversized `.rs` peer) adds that side's `unsupported_*` limit, matching the short-body cross-domain behavior. No report field change; `ANALYZER_VERSION` stays at 6, already bumped in this cycle.
        - **Tests added:** `lib/tests/l1/document_headers.rs`: `assert_large_rename_across_domains` driven by `large_rename_across_domains!`, one test per target (`document_header_large_markdown_rename_across_domains_in_every_mode` for `.md.disabled`, plus `document_header_large_rename_to_{text,python,rust,json,toml,yaml,cargo_manifest,cargo_lock}`), each in worktree, staged, and commits modes and both directions, asserting the rename row, `markdown_frontmatter`, the capture size limit on the other path's side, no limit on the guide, the Markdown-side effect, and no config change, declaration, or dependency change from the oversized path (about 2.0 s each); `document_header_rename_controls_keep_their_labels` (large `.md` ↔ `.md`, short `.md` ↔ `.md.disabled`, large `.rs` ↔ `.json`, both commit directions, 1.2 s); `document_header_same_domain_unreadable_side_keeps_file_level` (large → small `config.json`, both directions, 0.6 s). `cli/tests/l1/loaders.rs`: `loaders_large_markdown_rename_across_domains_keeps_its_label_in_json_and_plain` (JSON label and limit, plain effect and limit, 2.0 s). The nine per-target tests and the CLI test fail with the old guard restored; the controls pass under both.
        - **Docs:** `change-detection/docs/report.md` `#files` (unreadable-side routing with the `.disabled` example) and Limits and diagnostics (the long-body sentence now covers an oversized rename peer); `.claude/skills/change-detection/SKILL.md` Invariants; the comment at the guard in `assemble`.
- work completed for 'R11-F1 A size limit on one rename path hides successful analysis on the other' at 13:19:36

### Completion Report

- Outcome **complete**. Elapsed duration 57 min 53 s (12:21:43 → 13:19:36).
- Parent findings count: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Instance rows: 11 total = 8 fixed + 3 clean (R10-F1.8, R10-F1.11, R11-F1.4). Every row has verification evidence. No finding or instance ID is open.
- R10-F1: below-cutoff Markdown with a completed three-dash frontmatter envelope now keeps its decisive header in every mode.
        - Commit and index objects, and worktree files with a blob ID named by HEAD or the index, use the `header_len` prefix. A full read for a `#[path]` module attempts to reload the blob and can fail when the named blob is unavailable.
        - Disk-only bytes stay whole, within the window, only when they do not open with a completed frontmatter envelope.
        - `complete` now means exactly "the bytes are the whole document".
        - Peak footprint for the 48-guide, roughly 947 KiB closed-frontmatter worktree fixture went from 99.3 MiB to 5.7 MiB in the recorded runs.
- R11-F1: `assemble` tracks readability per side.
        - When both endpoints share a domain, an unreadable side still suppresses the comparison.
        - When the domains differ, each readable side runs in its own domain, so an oversized peer no longer turns a Markdown rename row into `file_level`.
- Reported changes: `ANALYZER_VERSION` 5 → 6. There are two edge-case changes, both documented in `docs/report.md`.
        - A disk-only `.md` module that opens with completed frontmatter is now a located limit instead of being parsed as Rust.
        - A committed `.md` module that is unchanged in the worktree can now resolve from a readable blob up to the 8 MiB full-file analysis bound.
- Changed files
        - Source: `change-detection/lib/src/side.rs`, `capture.rs`, `capture/worktree.rs`, `capture/snapshot.rs`, `lib.rs`, `report.rs`, `documentation/frontmatter.rs` (doc comment). Verifies R10-F1.5, .6, .8, .10, .11 and R11-F1.
        - Tests: `change-detection/lib/tests/l1/document_headers.rs`, `lib/tests/l1/parse_sharing.rs`, `lib/src/documentation/tests.rs`, `cli/tests/l1/loaders.rs`.
        - Docs and skills: `change-detection/docs/overview.md`, `change-detection/docs/report.md`, `.claude/skills/change-detection/SKILL.md`. Verifies R10-F1.13 and R11-F1.
        - Iteration records: `log.md`, `review-11.md` (frontmatter only).
- Final verification on macOS, run after all subagents finished
        - `just test` in `change-detection/` passed 799 L1 tests (21.718 s nextest time), zero skipped, none at or above 5 s. The longest new tests take about 2 s; load average was 7.1 on 10 cores. Verifies every fixed and clean row.
        - `just lint` exited 0 for both crates. `just check-tier-coverage change-detection` found 0 stranded tests. `git diff --check` passed.
        - Repeated measurements (dev-profile CLI, `/usr/bin/time -l`):
                - Guide-retention fixtures are recorded in R10-F1.5 and .6.
                - `change repo --base '75c6281ee^' --head 75c6281ee --json` took 58.03 s and peaked at 387.1 MiB. Review 11 measured 60.03 s and 504.1 MiB. Both JSON reports are 1,077,345 bytes.
        - No Windows cross-check was run. The changes are byte-level retention and per-side routing, with no path, filesystem, or OS-specific code.
- No author decisions were required, and no performance measurement was deferred.

### Record correction 2026-11-29, review 12

Two repair summaries said a committed Markdown-path Rust module could be
read at any size. The CLI found `notes::deep::probe` with a pinned module
padded to about 1.01 MiB. At 9 MiB the same module produced the Cargo
`analysis_limit_reached` record on both sides in worktree, staged, and
committed mode. The full-file limit remains 8 MiB. Removing only the
staged blob also showed that an ID named by the index does not guarantee
a reload, even with identical bytes on disk. The shorter retention
summary also omitted its envelope condition. In the direct worktree replay,
48 disk-only guides of roughly 947 KiB each peaked at 5.6 MiB with intact
frontmatter, 53.1 MiB with no fence, and 53.6 MiB with four-dash near-miss
fences. The original memory figures describe their closed-frontmatter
fixture. [Review 12 verification](review-12.md#previous-finding-verification)

## Implementation of Review Findings #12

> **started at:** 2026-11-29T13:29:38-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-12.md'
- this is iteration 12 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-10 and review-11 repairs are uncommitted in the working tree; this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R12-F1 | A referenced Git blob can replace readable worktree module bytes | fixed | every child below verified; worktree keeps bounded captured bytes where a reader needs them and shares them by oid; one disclosed remaining shape (a module at an unchanged path outside the retained file types) recorded in Progress |
| R12-F1.1 | Worktree: valid short `notes.md` module staged and on disk, only its index object missing/corrupt → new-side placement kept from captured bytes; Git error only where the object is required | fixed | `document_header_staged_module_with_an_unavailable_index_blob_keeps_its_placement`: intact, removed, corrupt → worktree `completed`, no object diagnostic, `notes::deep`; staged reports new-side `object_missing`/`object_unreadable` at `pkg/src/notes.md`. Failed before the fix (`module_path: null`). |
| R12-F1.2 | Worktree: same object named by HEAD and index, module on disk → new placement kept even when the old side reports the object unavailable | fixed | `document_header_module_blob_named_by_head_and_index_keeps_the_disk_placement`: worktree `completed` with `notes::deep` on both sides (the oid names the captured bytes, so the old side is served too; decision in Progress); commits fails at `notes.md` with no `notes::deep`. |
| R12-F1.3 | Documentation header consumers: ordinary guide unchanged and renamed `.md`→`.md` with blob unavailable → header and effects from disk; no disk copy → located failure | clean | `document_header_guide_with_an_unavailable_blob_reads_the_disk_header`: unchanged and `.md`→`.md` renamed guides keep all four effects from disk; no-disk-copy control is not `completed` with old-side failure at `docs/guide.md` and no old effect. Passed before and after. |
| R12-F1.4 | Staged and committed snapshots with missing/corrupt blobs → exit 1 with located object failures, no invented placements or effects | clean | staged and commits arms of the three tests above: `failed`/not `completed`, located object failures, no placements, test changes, or relationships. |
| R12-F1.5 | Ordinary full-byte inputs and rename dispatch (JSON, Rust, `Cargo.toml`, `Cargo.lock`, Markdown → `.disabled`) with the blob unavailable → scoped errors, captured input retained for any reader that needs it | fixed | `rename_routing::rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side`: JSON, Rust, `tools/Cargo.toml`, `Cargo.lock`, Markdown → `.disabled`, intact/removed/corrupt; worktree `completed` with the intact label and `unsupported_format` on the `.disabled` side; staged and commits `failed` with no detail. JSON case failed before (new-side `object_missing`). |
| R12-F1.6 | Disk-only module controls: short unstaged module, closed-envelope disk-only limit, pinned module above the window, pinned module over 8 MiB → boundaries kept | clean | `document_header_disk_only_rust_module_at_markdown_path_is_read_whole`, `document_header_disk_only_frontmatter_at_module_path_is_a_limit`, new `document_header_pinned_module_size_controls_in_every_mode` (just above the window resolves via blob; 9 MiB `analysis_limit_reached` on both sides, all modes). |
| R12-F2 | Markdown capture scans bodies and repeats frontmatter parsing | fixed | every child below verified; structural `header_scan`, one semantic parse per content, memoized views; measurements in Progress |
| R12-F2.1 | Worktree `of_unpinned`/`of_vec`: intact and four-dash guides → stop at the decisive boundary, no YAML decision, no body held after a closed near-miss fence | fixed | `documentation_kept_header_reads_like_the_whole_window` (21 shapes, scan bound asserted) and the 66k small-shape equivalence test; 48 × 947 KiB four-dash worktree 53.3 → 5.1 MiB |
| R12-F2.2 | Worktree pinned route and Git object retention → one bounded view per shared ID; semantic diagnostic left to cached analysis | fixed | `Cached::Full` memoizes the view for that entry and `retain_document` can seed it. The copied-guide test checks one documentation parse and bounded scans for an untracked worktree, staged and commit modes. Staged/commits near-miss footprint 5.8/5.9 → 4.8/4.7 MiB. The review 13 note below records cases where an already selected view is recomputed. |
| R12-F2.3 | Header views of already-full bytes and the test-only memory snapshot → view selected without another YAML parse; independent full reader kept | fixed | `capture_full_blob_header_view_is_selected_once`, `capture_retained_document_reuses_the_selected_view`; `MemorySnapshot::read_header` uses the same structural `DocumentHeader::of` (clean); public rename/label tests unchanged |
| R12-F2.4 | Documentation matcher, limits, projections (three-dash, four-dash, removed-fence; 1 and 48 copies) → same outputs, one semantic parse per distinct content | fixed | L1 copied-guides test (three-dash effects, four-dash located `malformed_document` at line 1, unfenced nothing, all modes); matcher now reads only the decisive prefix of a whole-kept document (newly found sibling) |
| R12-F2.5 | Bounded ambiguous, malformed, overflow fixtures (LF, CRLF, lone CR, BOM, invalid bytes, incomplete fence) → same results and bounded fallback | clean | undecidable shapes keep the whole window; both unit tests plus existing overflow, BOM, CRLF, lone CR, invalid-byte, and loader tests pass unchanged |
| R10-F1 | Markdown body size can hide valid documentation effects (remaining: full-read guidance) | fixed | only R10-F1.13 remained; fixed below |
| R10-F1.13 | Report full-read table, overview, repo skill → state the 8 MiB full-reader bound and the lower disk-only capture bound; distinguish header behavior from the full reader's limit | fixed | `docs/report.md` table and 9 MiB paragraph, `docs/overview.md`, repo skill, `Snapshot::read` doc state the 8 MiB reader bound, the disk-only capture bound, and the separate header bound that applies at any document size; behavior pinned by `document_header_pinned_module_size_controls_in_every_mode`; caller skill republished |

### Progress

- starting the work on 'R12-F1 A referenced Git blob can replace readable worktree module bytes' at 13:33:10
        - **Defect class:** a blob ID named by HEAD or the index is taken as proof that Git can return bytes the worktree already read, so capture drops those bytes and a later read depends on the stored object.
        - **Subagent repair (worktree capture):** `DocumentHeader::of_captured` (one `header_len` call) returns the prefix and, under the same rule as `of_unpinned`, the whole document when it fits the 1 MiB plus 4 KiB window and the selected prefix is empty or already spans the file. Known Markdown now keeps `Kept::Pinned { header, whole }`. A known non-input path that differs from HEAD at the same path (it is in a row that reads it) keeps bounded `Kept::Local` bytes (≤ 8 MiB). A path equal to HEAD still keeps nothing. `of_unpinned` delegates to `of_captured`, so it no longer calls `header_len` twice.
        - **Orchestrator decision, content-addressed sharing:** the subagent's first version served the new copies to the `new` side only. That left the old side reporting `object_missing` while `Kept::Bytes` inputs (`.json`, `.rs`, manifests) and the Markdown header prefix were already shared through the `ObjectCache` by oid, which was inconsistent. I seeded `Kept::Local` and `Kept::Pinned` whole bytes into the cache too and removed the subagent's `Source::Captured` variant, since a cached `Full` entry already serves both reads. The authority is the review's own R12-F1.1 expectation, "report a Git error only where an unavailable object is required": a blob ID is the hash of exactly those bytes, so once capture holds them the object is not required. This adds no memory (same `Arc`) and no object reads. The alternative was to stop sharing `Kept::Bytes`. I rejected it because every unchanged manifest and data file would then be read twice in worktree mode, and the old-side digest already comes from disk bytes without reading the object.
        - **Sites swept:** `read_one` Markdown known branch (fixed), `Kept::Nothing` known non-input branch (fixed: `assemble` reads every blob side of a row, including a `.disabled` rename target), `Kept::Nothing` equal to HEAD (clean: in no row, or in an `unchanged_on_disk` row that `assemble` skips), `Kept::Bytes` (clean, already captured), Cargo module traversal (fixed through `Snapshot::read`), documentation matcher and changed-row header reads (clean: served from the cached prefix), manifest and lockfile readers (clean: `Retain::Full`).
        - **Remaining shape, accepted as disclosed:** an unchanged `#[path]` module or target root at a path outside the retained file types, such as `notes.txt`, with an unavailable blob still reads the object on both sides and reports `object_missing`/`object_unreadable` (`partial`). Capture cannot know which arbitrary files are modules, and keeping every unchanged non-input file would hold the whole repository in memory. The spec allows a partial result with a located reason when required inputs cannot be captured ("Exit 1 … required inputs could not be captured reliably").
        - **Tests:** `document_header_staged_module_with_an_unavailable_index_blob_keeps_its_placement` (F1.1: intact, removed, and corrupt; worktree `completed` with `notes::deep`; staged fails with the new-side object located); `document_header_module_blob_named_by_head_and_index_keeps_the_disk_placement` (F1.2: worktree `completed`, no object diagnostic, `notes::deep` only; commits fails at `notes.md`); `document_header_guide_with_an_unavailable_blob_reads_the_disk_header` (F1.3/F1.4, including the no-disk-copy negative control); `rename_routing::rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side` (F1.5: JSON, Rust, `tools/Cargo.toml`, `Cargo.lock`, Markdown → `.disabled`, intact/removed/corrupt; worktree matches the intact label with no Git error; staged and commits `failed` with no detail); `document_header_pinned_module_size_controls_in_every_mode` (F1.6: just above the window resolves through the blob; 9 MiB is `analysis_limit_reached` on both sides). New helper `Repo::damage_object` in `tests/l1/common.rs`. Before the fix, F1.1, F1.2, and F1.5 failed (`new`-side `object_missing`, `module_path: null`), and F1.3, F1.4, and F1.6 passed.
        - **Docs:** `docs/report.md` full-read table (four rows by byte source, including the 8 MiB bound, which also corrects R10-F1.13) and content-address example; `docs/overview.md` worktree bullet; repo skill invariants "Markdown is header-only" and "A named oid is not a readable object".
        - Focused check: `cargo nextest run -p change-detection -E 'test(unavailable) | test(document_header) | test(rename) | test(parse_sharing) | test(capture)'`: 103 passed in 7.5 s. The longest test is 2.53 s.
- work completed for 'R12-F1 A referenced Git blob can replace readable worktree module bytes' at 13:49:32
- starting the work on 'R12-F2 Markdown capture scans bodies and repeats frontmatter parsing' at 13:49:32
        - **Defect class:** a whole-window semantic envelope parser (line table plus a YAML parse for near-miss fences) is used to choose which prefix to keep, so the choice scans bodies and repeats the parse before the per-content cache.
        - **Repair:** `documentation::header_len` is now `header_scan`, one bounded structural byte scan with no YAML and no line table. It decodes UTF-8 one character at a time over the scanned prefix only. A first line that can't open a fence returns 0 at the first disqualifying character. A `---` opener stops after the closing `---` line's terminator. A near-miss dash run of four or more stops after the first line repeating the same run, and returns 0 when no line repeats it (`read_document` gives `Read(none)` either way). The whole window is kept only for undecidable shapes: an unclosed `---`, a closing line ending at the cut or end of file or at invalid UTF-8, and the lone-CR blank-first-line edge that `opens_with_fence`'s `str::lines` split reads as an opener. The near-miss YAML decision is now made only by `read_document` behind the per-digest cache.
        - **Shared views (F2.2, F2.3):** `Cached::Full` carries a `OnceLock<DocumentHeader>`, so a blob shared by a Markdown path and a full reader selects its view once. Worktree capture hands the view `of_captured` already chose to the cache through `ObjectCache::retain_document`. The worktree pinned route still selects one prefix per disk file before seeding, because reads run in parallel. That scan now costs about the header size, so it was not worth serializing.
        - **Newly found sibling:** the documentation matcher (`documentation.rs`) parsed a document kept whole (an unfenced worktree `.md` within the bound, kept for `#[path]` full reads) across its whole body. It now reads only the `header_len` prefix. Fixed.
        - **Work counter:** new `testing::Parser::DocumentHeader` (test-fixtures only) records exactly the bytes prefix selection examined. Against the old `header_len`, the extended unit test failed with `lf: scanned 1052672` and the new L1 test failed with `[131079]`.
        - **Behavior note:** a short worktree `.md` that opens with a closed near-miss fence and has a body used to be kept whole (prefix equal to the window) and now keeps only its prefix. If Git does not name its bytes, a `#[path]` module route then gives `analysis_limit_reached`. If the closing fence ends the file, the prefix is the complete file and a full read can succeed. `ANALYZER_VERSION` stays 6. The uncommitted bump from 5 in this cycle chain covers it.
        - **Tests:** `documentation_kept_header_reads_like_the_whole_window` (21 shapes above and below the window: LF, CRLF, lone CR, BOM, four- and five-dash, indented, around prose, unclosed, mismatched `----`/`-----`, invalid-UTF-8 cut; asserts kept length, scan bound, and `DocFacts` equal to the whole read); `documentation_header_prefix_matches_the_whole_read_for_every_small_shape` (about 66k shapes of up to 5 tokens, complete and cut); `capture_full_blob_header_view_is_selected_once` and `capture_retained_document_reuses_the_selected_view` (one `Arc` view, full reader intact); L1 `document_header_copied_guides_are_parsed_once_and_scanned_to_the_fence` (1 and 6 copies of a 128 KiB guide; three-dash, four-dash, and unfenced; worktree, staged, and commits; same effects, located `malformed_document`, or nothing; exactly one documentation parse equal to the kept prefix; every prefix scan at most the header length).
        - **Measurements** (dev-profile CLI, `/usr/bin/time -l` peak footprint, 48 identical untracked guides with about 947 KiB of `docs/topics/ci-cd.md` padding; before is the pre-change working-tree binary): `---` worktree/staged/commits 6.5 (first run 5.6)/5.2/5.1 → 5.2/4.8/4.7 MiB, 48 effects; `----` 53.3/5.8/5.9 → **5.1**/4.8/4.7 MiB, 48 located malformed diagnostics; no fence 52.8/5.5/5.3 → 50.2/4.6/4.5 MiB, nothing reported. Review: near-miss worktree 53.6 MiB, intact 5.6 MiB. Load average 4.0–4.8 before and 10.7–12.1 after.
        - **Unfenced worktree retention:** the unfenced worktree row stays near 50 MiB on purpose. That copy is the bounded whole document R12-F1 needs for the disk-only Rust module route (at most 1 MiB plus 4 KiB per file), and review 12 asked to keep that route. It is storage only: the parse reads a 0-byte prefix.
        - Focused checks: `cargo nextest run -p change-detection -E 'test(document) | test(parse_sharing) | test(capture) | test(frontmatter) | test(unavailable) | test(rename)'` passed 157 of 157 (7.9 s at load about 11); `cargo nextest run -p change-detection-cli -E 'test(loaders)'` passed 18 of 18; `just lint` passed.
- work completed for 'R12-F2 Markdown capture scans bodies and repeats frontmatter parsing' at 14:29:40
- starting the work on 'R10-F1.13 Retention and full-read guidance' at 14:29:40
        - **Defect class:** a full-read capability is described without the 8 MiB reader bound that the implementation enforces.
        - **Sites:** `docs/report.md` full-read table (each row now states its bound: commit/index and pinned worktree "Up to the 8 MiB bound"; disk-only "within 1 MiB plus 4 KiB"; unknown long or fenced "No"), plus a new paragraph: a 9 MiB `notes.md` module is `analysis_limit_reached` on each side in every mode, and that limit is separate from documentation matching, which reads bounded frontmatter regardless of document size. `docs/overview.md` size-bound bullet (8 MiB and the disk-only capture bound). `.claude/skills/change-detection/SKILL.md` "Markdown is header-only" (separate full-reader and header bounds). `Snapshot::read` doc comment in `side.rs` (every source is held to `limit`). The Cargo module reader (`cargo/targets.rs`) already passes `MAX_ANALYZED_FILE_BYTES` and has no drifted comment (clean).
        - Behavior evidence: `document_header_pinned_module_size_controls_in_every_mode` (9 MiB gives `analysis_limit_reached` on both sides in all three modes; just above the window resolves).
        - Caller skill: `just publish-skills` republished `use-change-detection`, which transcludes `docs/overview.md` and `docs/report.md` (exit 0).
- work completed for 'R10-F1.13 Retention and full-read guidance' at 14:33:05

### Completion Report

- Outcome **complete**. Elapsed duration 1 h 10 min (13:29:38 → 14:39:40).
- Parent findings: 3 total = 3 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Instance rows: 12 total = 8 fixed + 4 clean (R12-F1.3, R12-F1.4, R12-F1.6, R12-F2.5). Every row has verification evidence. No finding or instance ID is open.
- R12-F1: worktree capture no longer drops readable disk bytes because Git names their blob.
        - Known Markdown keeps the bounded whole document under the existing disk-only rule.
        - A known non-input path that differs from HEAD keeps its bounded bytes.
        - Known object ids share captured bytes through `ObjectCache`. A reader that needs bytes outside the captured prefix can still report `object_missing`/`object_unreadable`.
        - Disclosed remaining shape: an unchanged module outside the retained file types, such as `notes.txt`, whose object is unavailable is still `partial` with a located diagnostic. The spec allows this for inputs that cannot be captured reliably, and keeping every unchanged file would be unbounded.
- R12-F2: prefix selection is a bounded structural scan with no YAML.
        - The near-miss decision is made once per content, behind the documentation cache.
        - Full cached blobs memoize their view while that entry is retained. The matcher can reselect the boundary when the view is the whole file, and upgrading a header-only entry to full bytes can discard a previously selected view.
        - The matcher reads only the decisive prefix of a document kept whole.
        - The 48-copy four-dash worktree fixture went from 53.3 to 5.1 MiB with identical diagnostics.
- R10-F1.13: the full-read guidance now states the 8 MiB reader bound, the disk-only capture bound, and the distinction from the documentation read, which applies its own frontmatter bound regardless of document size.
- Reported changes: `ANALYZER_VERSION` stays 6. The bump from 5 is still uncommitted in this cycle chain, and both edge-case changes are documented in `docs/report.md`.
        - With an unavailable object, worktree reports keep disk-derived results instead of a Git error where captured bytes cover the oid.
        - A worktree `.md` with a closed near-miss fence and a body emits a module size limit when Git does not name its bytes. A file ending at the fence can still be read in full.
- No author decisions needed human review. The content-addressed sharing choice is recorded in the R12-F1 Progress entry.
- Changed files
        - Source: `change-detection/lib/src/side.rs`, `capture.rs`, `capture/worktree.rs`, `capture/snapshot.rs` (R12-F1, R12-F2.2, R12-F2.3); `documentation/frontmatter.rs`, `documentation.rs`, `lib.rs` (`Parser::DocumentHeader`) (R12-F2).
        - Tests: `change-detection/lib/tests/l1/common.rs` (`Repo::damage_object`), `lib/tests/l1/document_headers.rs`, `lib/tests/l1/rename_routing.rs` (R12-F1); `lib/src/documentation/tests.rs`, `lib/src/capture/snapshot.rs` inline tests, `lib/tests/l1/document_headers.rs` (R12-F2).
        - Docs and skills: `change-detection/docs/report.md`, `docs/overview.md`, `.claude/skills/change-detection/SKILL.md` (R12-F1, R12-F2, R10-F1.13); `~/.claude/skills/use-change-detection` republished.
        - Iteration records: `log.md`, `review-12.md` (frontmatter only).
- Final verification on macOS, after every subagent finished
        - `just test` in `change-detection/` passed 808 L1 tests in 23.313 s of nextest time, with 0 skipped and none at or above 5 s. It verifies every row.
        - `just lint` exited 0 for both crates with 0 warnings. `just check-tier-coverage change-detection` reported 0 stranded tests. `git diff --check` passed.
        - Repeated measurements (dev-profile CLI, `/usr/bin/time -l`, load average 9–13 from other host activity):
                - `change repo --base '75c6281ee^' --head 75c6281ee --json` took 58.33 s and peaked at 382.0 MiB. Review 12 measured 60.97 s and 413.7 MiB. The output was `completed` and 1,077,345 bytes, the same size as before.
                - Guide table (worktree / staged / commits MiB, three-dash fences, identical untracked copies, so one new-side effect per guide; every run `completed` with the expected effect count):

                | Guides | Review 12 | This cycle |
                |---|---:|---:|
                | 24 short | 4.2 / 4.0 / 4.0 | 3.9 / 3.8 / 3.6 |
                | 48 short | 4.4 / 4.2 / 4.0 | 4.2 / 3.8 / 3.8 |
                | 24 at about 947 KiB | 7.8 / 8.1 / 7.8 | 5.7 / 4.7 / 4.6 |
                | 48 at about 947 KiB | 7.1 / 6.5 / 6.4 | 5.0 / 4.8 / 4.7 |
                | 48 at about 1.9 MiB | 8.9 / 8.8 / 8.3 | 6.0 / 5.8 / 5.7 |
                | 24 at about 3.8 MiB | 8.9 / 8.3 / 8.3 | 7.7 / 7.6 / 7.6 |
                | 48 at about 3.8 MiB | 9.0 / 8.8 / 8.7 | 8.0 / 7.7 / 7.7 |

                - The five staged Rust controls were not re-run. Those fixtures hold no Markdown, staged capture never takes the changed worktree `Kept` paths, and the `ObjectCache` change affects only header views. The committed sample exercises the same object cache and shows no regression.
        - No Windows cross-check was run. The changes are byte-level retention, a byte scanner, and cache sharing, with no path, filesystem, or OS-specific code.
- No performance measurement was deferred.

### Record corrections, 2026-11-29 (review 13)

The behavior note and completion report generalized the disk-only size
limit to every closed near-miss fence. In the public CLI probe with
`#[path = "notes.md"]`, both three- and four-dash files that ended at the
closing fence were readable in full and produced no size limit at
`notes.md`. Adding a body made the worktree-only routes emit the limit.
Staging the same bytes supplied a full read again. The statements above
now describe that boundary.

The completion report also described prefix selection as once per full
blob. The public `analyze_recording_parses` probe recorded two 39-byte
structural scans of a header ending at EOF in worktree, staged and
commit modes, with one documentation parse in each. The matcher calls
`header_len` again for a view marked complete. The worktree rename from
`.txt` to `.md` also reselected its view after the associated full read.
The revised text scopes memoization to its cache entry and states the
copied-guide test's actual modes. The 1 MiB YAML bound and 4 KiB envelope
allowance still apply. [Review 13 verification](review-13.md#previous-finding-verification)

The remaining missing-object note also described every extension other
than `.rs` and `.md` as losing access to an unchanged module. With the
same Rust contents and the stored object removed, `notes.json` completed
and preserved `notes::deep`, while `notes.txt` produced a partial result
with located object errors. The exception is now stated in terms of the
file types whose full bytes capture retains.

## Implementation of Review Findings #13

> **started at:** 2026-11-29T14:55:12-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-13.md'
- this is iteration 13 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-10 through review-12 repairs are uncommitted in the working tree; this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R13-F1 | Fenced Markdown can establish a Rust test placement | fixed | every child below verified; the module walk rejects a `.md` route that opens with a closed envelope (shared `HeaderScan::envelope` decision) and emits `module_path_unknown` at that path on that side |
| R13-F1.1 | Disk-only Markdown at a Rust module path, header-only and with body, three- and four-dash → decline new placement with a located limit; keep old placement | fixed | `document_header_fenced_markdown_module_declines_its_rust_placement_in_every_mode` disk-only rows (three/four dash, header-only/with body): new side has exactly the `module_path_unknown` limit at `notes.md`, probe placed old side only; failed before the fix |
| R13-F1.2 | Full reads in worktree (pinned), staged, commits, with and without body → same side-local decision in every mode; Git-object failures preserved | fixed | same test, pinned/staged/commits rows give the same result; `document_header_fenced_markdown_module_with_an_unavailable_blob_keeps_object_failures`: worktree completes, staged reports new-side `object_missing`/`object_unreadable` at `notes.md` |
| R13-F1.3 | Cargo explicit `[[test]]` target root at `notes.md` → keep target metadata and old placement; no new-side descendant | fixed | `document_header_fenced_markdown_test_target_root_keeps_only_the_old_placement`: `checks` target keeps `deep` on the old side only; target metadata retained |
| R13-F1.4 | Build-script tree importing the Markdown module → old-side `build_script` evidence kept; scoped limit for new branch | fixed | `document_header_fenced_markdown_build_script_module_keeps_old_side_evidence`: `build_script` limit at `deep.rs` is old-side only (was `both`) plus new-side limit at `notes.md`; genuine Rust control stays `both` |
| R13-F1.5 | Declaration roles and `#[cfg(test)]` Markdown alias → keep genuine production role; no Markdown-derived test role or conditional limit on the descendant | fixed | `document_header_fenced_markdown_test_alias_adds_no_role_or_gate`: helper production only, no `conditional_compilation` limit on `deep.rs`; genuine Rust control gives both roles and the limit |
| R13-F1.6 | Controls: valid three-dash doc effect, four-dash diagnostic, genuine Rust `notes.md` → unchanged | clean | controls in the every-mode test: three-dash effect, four-dash `malformed_document`, genuine Rust placed on both sides; `documentation_closed_envelope_matches_the_header_decision` (13 shapes) |
| R13-F1.7 | Report, overview, caller skill, `GitSnapshot::read` comment → describe the shared Rust-placement check for fenced Markdown and when a size limit applies | fixed | `docs/report.md`, `docs/overview.md`, repo skill, `Snapshot::read`/`GitSnapshot::read` comments describe the fenced-Markdown placement check and when a size limit applies; `just publish-skills` exit 0 |
| R13-F2 | Scanning an undecided Markdown header takes materially longer | fixed | every child below verified; line-oriented search (`BufRead::skip_until` + bulk `from_utf8`) and `DocumentHeader::selected` carried through cache promotion, aliases, matcher and memory snapshot |
| R13-F2.1 | Unpinned and pinned worktree capture, 48 × 947 KiB unterminated / four-dash divider → bounded fallback, same output, no material CPU increase | fixed | 48 × 947 KiB worktree user CPU: unterminated 2.64 → 1.67 s untracked, 2.64 → 1.65 s pinned; divider 2.63 → 1.66 s, 2.61 → 1.65 s; JSON byte-identical; footprint unchanged (~52 MiB, bounded window) |
| R13-F2.2 | Staged and committed object capture → same efficient bounded search | fixed | staged/commits unterminated 0.13 → 0.08 s, divider 0.10 → 0.08 s (closed control 0.08 s); one scan per content asserted in `document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher` |
| R13-F2.3 | Header-to-full cache promotion and full-file aliases → reuse an already selected view; keep the full read | fixed | same test: `.txt`→`.md` rename and both-suffix alias recorded `[1052672, 1052672]`, short closed header renamed `[39, 39]` before; one scan in every mode after; full and header outputs unchanged |
| R13-F2.4 | Matcher and memory snapshot → carry the selected length so the matcher does not reselect; one semantic parse | fixed | same test: closed header without body `[39, 39]` and complete undecided guide `[900015, 900015]` before; one scan plus one documentation parse of the kept prefix after; memory snapshot passes `selected` |
| R13-F2.5 | Early-stop and reported-bound controls → unchanged results, window and early stop | clean | equivalence oracles unchanged and passing (`documentation_kept_header_reads_like_the_whole_window`, small-shape test, closed-envelope test, cache tests); new `frontmatter_line_search_matches_the_character_decoder` (~7,400 shapes, every offset); closed control 1.57 → 1.53 s identical output |

### Progress

- starting the work on 'R13-F1 Fenced Markdown can establish a Rust test placement' at 14:55:38
        - **Defect class:** Rust quoted inside a recognized, closed Markdown frontmatter envelope is accepted as a side-local Rust module route whenever a full byte source happens to be available.
        - **Repair:** `cargo::targets::walk`, the one reader that feeds captured bytes to Rust module recovery, now checks every Markdown path (`side::is_markdown_path`) with the new `documentation::opens_closed_envelope` before `RustCache::module_declarations`. A closed envelope ends that route with a located `module_path_unknown` limit (`analysis: cargo`, the walking side, the `.md` path) and marks the walk incomplete, so the old side keeps its genuine placement and the new side places nothing below the file. The check reads the full bytes when `Snapshot::read` returned them (`complete: true`). When the read was `TooLarge` or failed, it reads `Snapshot::read_header` instead. When the closing line is recognized within the 1 MiB plus 4 KiB header window, every mode therefore makes the same placement decision, including a disk-only or pinned worktree, staged and commits, at any body size. `opens_closed_envelope` and `header_scan` now share one `HeaderScan::envelope` decision (`Absent`, `Closed { end, terminated }`, `Undecided`). `header_len` results are unchanged. A closing line at the last byte counts as closed only when the bytes are the whole document.
        - **Decision, limit kind:** `module_path_unknown` in every mode. Alternative 1: `analysis_limit_reached`, which the disk-only body case already emitted. I rejected it because the docs define that code as a size bound, and a header-only file well under every bound would have to report a size limit. Alternative 2: a new limit code, rejected as a schema change for something `module_path_unknown` already means ("literal declarations could not establish a module path"). The schema is unchanged. The `report.md` code table now names this case.
        - **Decision, header fallback instead of header-first:** checking `read_header` before every full read would load a genuine Rust `.md` module's pinned blob twice, because the cache keeps a header entry and then the full read reloads it. Consulting the header only when the full read gave no bytes costs nothing on the common path. It also means a stored object that cannot be read is not reported when the captured frontmatter already decides (worktree with an unavailable index blob), since that read is not required. When the header read fails as well (staged or commits with the object damaged), the original `object_missing`/`object_unreadable` is reported unchanged.
        - **Decision, scope:** the check applies only to Markdown paths. A `.rs` file never gets it, so ordinary Rust syntax recovery is unchanged. Cargo-script frontmatter (`---cargo`) is not a fence for `header_len` in any case, and is in the unit test.
        - **Disclosed edge:** a `.md` file whose `---` opener is not closed within the 1 MiB plus 4 KiB header window is not a recognized closed envelope. Documentation reports `analysis_limit_reached` for an LF or CRLF opener in that case. The fallback currently omits that limit when a lone CR ends the opening line. Module discovery keeps its previous size-dependent behavior (parsed as Rust when the full read is available, `analysis_limit_reached` otherwise). This matches the review's "recognized closed" scope.
        - **Sites swept:**
                - `cargo::targets::walk`: fixed. It covers ordinary module routes, every Cargo target root (lib/bin/test/example/bench, explicit or automatic), and the build-script root, because `CargoSide::module_index` walks each distinct root through it.
                - Test identity, declaration-role projection, cfg/`conditional_compilation` and `build_script` limits, and `TargetUnknown`/`ModulePathUnknown` on descendants: clean, fixed through the walk. They are all derived from `ModuleMap` routes in `cargo.rs` `module_index`/`rust_context_with`.
                - `source::RustCache::module_declarations`: clean. Its only caller is the walk, through `rust_context`.
                - `source::compare_rust_file` / `FileFacts::analyze`: clean. Changed-row dispatch (`lib.rs` `classify_path`) sends only `.rs` paths to Rust, and a changed `.md` goes to documentation through `read_header`.
                - `cargo.rs` `load_manifest` full read: clean (TOML only).
                - `include!`-like handling: clean. It is reported as a `macro_expansion`/`generated_code` limit from Rust facts and never followed to read another file.
                - Documentation matcher and changed-row header reads: clean, unchanged.
        - **Tests (Level 1, `lib/tests/l1/document_headers.rs`):** each failed before the fix, at its first fenced case, with `placement_limits` `[]` instead of the new-side `module_path_unknown`, or a new-side `notes::deep` record.
                - `document_header_fenced_markdown_module_declines_its_rust_placement_in_every_mode` (F1.1, F1.2, F1.6): three and four dashes, header-only and with body, plus a genuine Rust control, each in disk-only, worktree-pinned, staged and commits. It asserts the exact limit set at `notes.md`, the probe record `(old placed, new not)`, the three-dash documentation effect and the four-dash `malformed_document`. The control asserts no limit and both sides placed.
                - `document_header_fenced_markdown_module_with_an_unavailable_blob_keeps_object_failures` (F1.2): the index object is removed or corrupted. The worktree is `completed` with no object error and the same decision. Staged reports exactly the new-side object failure at `notes.md` and no test records.
                - `document_header_fenced_markdown_test_target_root_keeps_only_the_old_placement` (F1.3): `[[test]] checks` rooted at `notes.md`. Fenced cases keep `checks`/`["deep"]` on the old side only and give a new-side limit. The control keeps both sides.
                - `document_header_fenced_markdown_build_script_module_keeps_old_side_evidence` (F1.4): fenced `build_script` at `deep.rs` is `[Old]` (was `[Both]`) with the new-side limit at `notes.md`. The control is `[Both]`.
                - `document_header_fenced_markdown_test_alias_adds_no_role_or_gate` (F1.5): genuine `mod deep;` plus `#[cfg(test)] #[path = "notes.md"]`. Fenced: `helper` is `[Production]`, there is no `conditional_compilation` at `deep.rs`, and only `module_path_unknown` at `notes.md`. Genuine Rust control: `[Production, Test]` and `conditional_compilation` on `both`.
                - Unit test `documentation::tests::documentation_closed_envelope_matches_the_header_decision`: 13 shapes, including LF, CRLF, BOM, a closing line at EOF complete versus cut, unclosed, unrepeated and mismatched near misses, Rust, a leading blank line, `---cargo`, and a closing line past the window.
                - Updated `document_header_disk_only_frontmatter_at_module_path_is_a_limit`: `analysis_limit_reached` → `module_path_unknown` (the deliberate decision above).
        - **Output change for previously correct inputs:** only the disk-only worktree `.md` module with a closed envelope and a body. Its new-side limit code changes from `analysis_limit_reached` to `module_path_unknown`. Placements and other records are unchanged. `ANALYZER_VERSION` stays 6, covered by the uncommitted bump from 5 in this cycle chain.
        - **Docs:** `change-detection/docs/report.md` (Mermaid decision flow, "Fenced Markdown is never Rust" paragraph, full-read table reduced to non-fenced files, the closing example rewritten to the `summary: |` case with its mode-independent result, `module_path_unknown` code row), `docs/overview.md` size-bounds bullet, `.claude/skills/change-detection/SKILL.md` "Markdown is header-only", `Snapshot::read` doc (`side.rs`) and the `GitSnapshot::read` comment (`capture/snapshot.rs`, which said a closed envelope is never kept whole; a file ending at the closing line is). The caller skill transcludes both pages: `just publish-skills` exited 0.
        - **Focused checks:**
                - `cargo nextest run -p change-detection -E 'test(fenced_markdown)'`: 5 of 5 failed before the fix and 5 of 5 passed after (longest 0.97 s).
                - `cargo nextest run -p change-detection -E 'test(document_header) | test(module) | test(target) | test(build_script) | test(role) | test(frontmatter) | test(documentation)'`: 234 of 234 passed. The longest test is 2.01 s, an existing large-rename test.
                - The wider slice adding `parse_sharing`, `capture`, `header`, `rename` and `unavailable` passed 310 of 310 (longest 3.48 s at load 15).
                - `test_identities::`, `analysis::`, `analyze::`, `target_discovery::` and `robustness::` passed 413 of 413.
                - `cargo nextest run -p change-detection-cli -E 'test(loaders)'`: 18 of 18 passed.
                - `just lint` exited 0 with 0 warnings.
- work completed for 'R13-F1 Fenced Markdown can establish a Rust test placement' at 15:19:13
- starting the work on 'R13-F2 Scanning an undecided Markdown header takes materially longer' at 15:19:13
        - **Defect class:** avoidable structural work to resolve or reuse a bounded Markdown prefix: the undecided-envelope search decoded every character of the window, and readers reselected a prefix that had already been chosen for the same content.
        - **Repair, search:** `HeaderScan::closing` (shared by `header_scan` and `opens_closed_envelope` through `HeaderScan::envelope`) now reads each candidate line with the new `any_line`: one LF search with `BufRead::skip_until` (the platform `memchr`, which is precompiled in std and stays fast in the unoptimized dev profile), a `contains(b'\r')` check for CRLF and lone-CR terminators, and one bulk `std::str::from_utf8` per line, using `Utf8Error::valid_up_to` to end the decoded text at the first invalid or incomplete character exactly where the character decoder did. The per-character `line` stays only for the first line and the lone-CR blank-line probe (`could_open`), which stop at the first character that cannot open a fence. The window, BOM handling, near-miss rule, and `Undecided` fallback are unchanged. The returned boundary and recorded scan length stay the same. The recorded scan length tracks the decoded line boundary. The LF search can also read up to the next LF or the end of the window past a lone CR or an invalid byte. No dependency: the `memchr` crate is only in the lockfile, and measured at opt-level 0 its `memchr2` loop over the 48-guide window took 156 ms against 28 ms for `skip_until`.
        - **Repair, reuse:** `DocumentHeader` now carries `selected`, the `header_len` chosen when the view was made (`of`, `of_vec`, `of_captured`, `of_unpinned`), and `DocumentHeader::prefix()` returns that prefix and whether it is the whole document. The documentation matcher reads `prefix()` instead of calling `header_len` again on a `complete` view. `ObjectCache::retain_full`, behind `retain`, `retain_document`, and the header-to-full promotion in `ObjectCache::read`, keeps a view already selected for the id (a `Cached::Header`, or an initialized `Cached::Full` view) when the whole blob is stored. A full reader at a `.txt` alias or a later full read of the same blob therefore no longer drops the view, and the independently requested full read is kept. Output is unchanged, so `ANALYZER_VERSION` stays 6 and no doc under `change-detection/docs/` changes. The repository skill's "Markdown is header-only" paragraph now names the line search, `selected`, and the retained view.
        - **Sites swept:**
                - `documentation/frontmatter.rs` `header_scan`/`header_len` and `HeaderScan::closing`: fixed (line search).
                - `documentation/frontmatter.rs` `opens_closed_envelope`: fixed through the same `HeaderScan::envelope`. The R13-F1 tests pass unchanged.
                - `cargo/targets.rs` `opens_with_markdown_envelope`: clean. It decides a `.md` module path's envelope from an independently requested full read, or from `read_header` only when that read is unavailable. It repeats the structural envelope scan on the bytes from that reader. The LF and CRLF search is faster on the measured guide workloads.
                - `side.rs` `DocumentHeader::of`/`of_vec`/`of_captured`/`of_unpinned`: fixed (carry `selected`).
                - `capture/snapshot.rs` `digest_objects` (`retain` or `retain_header(of_vec)`), `ObjectCache::read` (promotion), `retain_document`, `retain_header`: fixed through `retain_full`. `ObjectCache::read_header` (`OnceLock::get_or_init`, or the stored header): clean.
                - `capture/snapshot.rs` `GitSnapshot::read_header` `Source::Bytes` arm (`DocumentHeader::of` per call): clean, because capture never gives a Markdown path `Source::Bytes` (Markdown always retains `Header`) and every `read_header` caller reads Markdown only. `Source::Header` returns the stored view: clean.
                - `capture.rs` worktree loop (`Kept::Pinned` → `retain_document`/`retain_header`; `Kept::Bytes`/`Kept::Local` → `retain`): fixed. A `.txt` copy retained after the `.md` copy keeps the `.md` view.
                - `capture/worktree.rs` `read_leaf` (`of_unpinned`, `of_captured`): clean. One selection per disk file read, as R12-F2 decided for parallel reads, now with the fast search.
                - `documentation.rs` matcher `read`: fixed (`prefix()`).
                - `lib.rs` changed-row dispatch (`read_header` → `header.bytes`): clean. It selects nothing.
                - Test-only `side.rs` `MemorySnapshot::read_header` and `documentation/tests.rs` `Counting`: clean. The view carries `selected`, so the matcher no longer selects it a second time.
        - **Tests:**
                - New L1 `document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher` (`lib/tests/l1/document_headers.rs`): five shapes in untracked worktree, worktree-pinned, staged, and commits. They are an unclosed `---` guide of exactly 1 MiB plus 4 KiB renamed `.txt`→`.md`, the same guide at both suffixes, a closed header with a body renamed `.txt`→`.md`, a closed header with no body, and an unclosed opener of 900,015 bytes. Each mode asserts exactly one `Parser::DocumentHeader` scan, no longer than the kept prefix, and one `Parser::Documentation` parse of exactly the kept prefix. It also asserts the guide's documentation effect, or none, and no documentation limit. Before the fix it failed in every one of the 20 mode × shape cells. The unclosed window shapes recorded `[1052672, 1052672]`, and `[1052672, 1052672, 1052672]` for both suffixes worktree-pinned. The closed renamed shape recorded `[39, 39]` in both worktree modes. Closed no-body recorded `[39, 39]` and the 900,015-byte shape `[900015, 900015]` in all four modes. After the fix every cell records one scan. It runs in 1.28 s.
                - New unit test `documentation::frontmatter::tests::frontmatter_line_search_matches_the_character_decoder` (`lib/src/documentation/frontmatter/tests.rs`): for about 7,400 shapes of up to four pieces (dashes, LF, CR, CRLF, space, text, BOM, an invalid byte, an incomplete three-byte character) and every start offset, `any_line` returns the same line (content, end, terminated, lone CR) and records the same scan length as the character decoder `line(start, |_| true)`.
                - The oracles `documentation_kept_header_reads_like_the_whole_window`, `documentation_header_prefix_matches_the_whole_read_for_every_small_shape`, `documentation_closed_envelope_matches_the_header_decision`, `capture_full_blob_header_view_is_selected_once` and `capture_retained_document_reuses_the_selected_view` pass unchanged (the last one's literal view now spells `selected: 0`).
        - **Measurements** (`/tmp/r13-bench/bench.sh`: dev-profile CLI, `/usr/bin/time -l`, 48 identical untracked guides with 947 KiB of `docs/topics/ci-cd.md` padding whose standalone dash lines are `***`; before is `/tmp/r13-bench/change-before`, the saved pre-repair binary; user CPU s / peak footprint MiB; the second worktree and pinned pair is a repeat run):

                | Variant | Mode | Before | After |
                |---|---|---:|---:|
                | unclosed `---` | worktree | 2.64 / 52.9 (2.57) | 1.67 / 52.9 (1.66) |
                | unclosed `---` | pinned | 2.64 / 51.7 (2.60) | 1.65 / 52.5 (1.65) |
                | unclosed `---` | staged | 0.13 / 8.0 | 0.08 / 8.0 |
                | unclosed `---` | commits | 0.13 / 7.9 | 0.08 / 8.0 |
                | `----` divider, no repeat | worktree | 2.63 / 52.3 (2.56) | 1.66 / 53.4 (1.65) |
                | `----` divider, no repeat | pinned | 2.61 / 52.4 (2.54) | 1.65 / 52.5 (1.65) |
                | `----` divider, no repeat | staged | 0.10 / 5.9 | 0.08 / 6.0 |
                | `----` divider, no repeat | commits | 0.10 / 5.9 | 0.08 / 5.9 |
                | closed `---` control | worktree | 1.57 / 6.5 (1.53) | 1.53 / 6.4 (1.53) |
                | closed `---` control | pinned | 1.58 / 6.3 (1.54) | 1.54 / 6.5 (1.53) |
                | closed `---` control | staged | 0.08 / 6.0 | 0.08 / 6.2 |
                | closed `---` control | commits | 0.08 / 5.9 | 0.08 / 6.1 |

                All twelve JSON reports are byte-identical before and after (`cmp`), and every run exited 0. The load averages were 8.61 before and 7.09 after for the first runs, and 5.82 and 5.27 for the repeat. The undecided worktree cases now sit at the pre-R12 1.65 s level, about 0.12 s above the closed control. That 0.12 s is the bounded 1 MiB plus 4 KiB search, which these inputs require. The roughly 52 MiB footprint of the undecided worktree rows is unchanged: those rows keep each window because the envelope is undecided.
        - **Focused checks:**
                - `cargo nextest run -p change-detection -E 'test(document) | test(frontmatter) | test(header) | test(parse_sharing) | test(capture) | test(rename) | test(unavailable) | test(fenced_markdown) | test(envelope)'`: 168 of 168 passed. The longest test was 2.68 s (`rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side`).
                - `cargo nextest run -p change-detection-cli -E 'test(loaders)'`: 18 of 18 passed (longest 1.89 s).
                - `just lint` exited 0.
- work completed for 'R13-F2 Scanning an undecided Markdown header takes materially longer' at 15:47:45
- orchestrator reconciliation at 15:54:38
        - Inspected the combined diff: the fenced-envelope check sits at the single module reader (`cargo::targets::walk`), applies only to Markdown paths, and lets a failed read stay a failure when the header cannot decide. `DocumentHeader::selected` is set by every constructor and read by the matcher. The new `frontmatter/tests.rs` is declared by `mod tests;` in `frontmatter.rs`.
        - **Remaining edge, accepted:** a `.md` module that opens `---` with no closing line inside the 1 MiB plus 4 KiB window is not a closed envelope, so its old behavior stays: it is parsed as Rust when a full read is available and gets `analysis_limit_reached` otherwise. The review scoped the repair to the recognized closed envelope ("No further fence recovery is needed").
        - **Repeated measurements** (orchestrator, dev CLI, `/usr/bin/time -l`; "before" is `/tmp/r13-bench/change-before`, built after R13-F1 and before R13-F2):
                - `change repo --base '75c6281ee^' --head 75c6281ee --json`: before 57.07 s and 400.2 MiB, after 58.73 s and 379.9 MiB. Both outputs are 1,077,345 bytes and byte-identical, the same size as review 13's. Load 4.9–10.
                - Five staged controls, rebuilt as small fixtures because review 13 saved none (best of three; small Rust edit, 30-module tree, build-script tree, cross-package `#[path]` import, JSON edit): before 74/76/76/75/19 ms, after 77/78/78/77/21 ms. JSON outputs are byte-identical. The absolute values include process start for these fixtures and are not comparable with review 13's 25/76/74/24/16 ms.
                - Tracked-guide size series (`/tmp/r13-series/series.sh`, unchanged closed-header guides with `src/lib.rs` edited, worktree / staged / commits peak MiB; each run had the expected two `documentation_declared` effects per guide):

                | Guides | Before | After |
                |---|---:|---:|
                | 24 short | 6.0 / 6.0 / 5.8 | 6.2 / 6.0 / 6.0 |
                | 48 short | 6.3 / 5.9 / 5.9 | 6.4 / 6.2 / 5.9 |
                | 24 at about 947 KiB | 6.2 / 5.8 / 7.9 | 6.2 / 6.0 / 5.9 |
                | 48 at about 947 KiB | 6.2 / 5.9 / 6.0 | 6.3 / 6.1 / 6.0 |
                | 48 at about 1.9 MiB | 6.5 / 6.0 / 6.1 | 6.5 / 6.2 / 6.2 |
                | 24 at about 3.8 MiB | 10.0 / 9.9 / 9.8 | 10.0 / 9.9 / 9.8 |
                | 48 at about 3.8 MiB | 10.2 / 9.7 / 9.6 | 10.2 / 9.8 / 9.9 |

                Before and after agree within noise. This fixture differs from review 13's, which gave lower absolute values, so compare only within this table.
                - The 48 × 947 KiB undecided and closed guide workloads are in the R13-F2 entry above, with before and after numbers.

### Completion Report

- Outcome **complete**. Elapsed duration 1 h 5 min (14:55:12 → 15:54:38).
- Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Instance rows: 12 total = 10 fixed + 2 clean (R13-F1.6, R13-F2.5). Every row has verification evidence, and no finding or instance ID is open.
- R13-F1: the Rust module walk declines a `.md` route when it recognizes a closed Markdown envelope within the header window. It uses the same structural fence decision as documentation and emits `module_path_unknown` at that path on that side.
        - Disk-only, pinned worktree, staged, and commit reads now agree, with and without a body.
        - The old-side placement, target metadata, build-script evidence, and production roles survive.
        - Git-object failures stay located.
        - Decision: `module_path_unknown` was chosen over `analysis_limit_reached` because the file is under every size bound, and over a new code because no schema change is needed. This changes the limit code for one previously reported shape, a disk-only `.md` module with a closed fence and a body. It is recorded in the R13-F1 entry and the docs.
- R13-F2: the closing-line search is now line-oriented with bulk UTF-8 validation. `DocumentHeader` carries its selected length through cache promotion, full-reader aliases, the matcher, and the test-only memory snapshot.
        - Undecided 48 × 947 KiB worktree runs went from 2.64 to 1.67 s of user CPU, back at the pre-R12 level.
        - The five alias and matcher fixture shapes now get one prefix selection per content in every mode. Worktree capture selects a view per disk file, and the Cargo module check performs a separate structural scan.
        - Outputs are byte-identical.
- No author decisions need human review.
- Changed files
        - Source (R13-F1): `change-detection/lib/src/cargo/targets.rs`, `lib/src/documentation.rs`, `lib/src/documentation/frontmatter.rs`, `lib/src/side.rs` (doc), and `lib/src/capture/snapshot.rs` (comment).
        - Source (R13-F2): `lib/src/documentation/frontmatter.rs`, `lib/src/side.rs`, `lib/src/documentation.rs`, and `lib/src/capture/snapshot.rs`.
        - Tests: `lib/tests/l1/document_headers.rs` (five `fenced_markdown` tests, one updated limit test, and `document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher`), `lib/src/documentation/tests.rs` (closed-envelope unit test), and the new `lib/src/documentation/frontmatter/tests.rs` (line-search equivalence).
        - Docs and skills: `change-detection/docs/report.md`, `docs/overview.md`, and `.claude/skills/change-detection/SKILL.md`; `use-change-detection` was republished.
        - Iteration records: `log.md` and `review-13.md` (frontmatter only).
- Final verification on macOS, run after both subagents had finished
        - `just test` in `change-detection/` passed 816 of 816 L1 tests in 21.910 s of nextest time, with 0 skipped and none at or above 5 s. It verifies every row.
        - `just lint` exited 0, `just check-tier-coverage change-detection` reported 0 stranded tests, and `git diff --check` passed.
- No Windows cross-check was run. The changes are a byte scanner, view metadata, and a module-route decision, with no path, filesystem, or OS-specific code.
- No performance measurement was deferred.

### Record corrections, 2026-11-29 (review 14)

- The scan description treated invalid UTF-8 as the only source of extra
  lookahead. The implementation first searches for LF, including past a
  lone CR and into the body of a short closed CR header. The reported
  scan length records the resulting line endpoint. In a CLI replay of
  the 48-guide fixture with lone CR, the saved pre-repair CLI took 2.71
  user CPU seconds and the repaired CLI took 18.60 with byte-identical
  JSON. The public counter reported 39 bytes for the short closed header,
  even though the LF search looks through the body on that input.
- The completion report generalized one selection per content from the
  alias and matcher fixtures to every reader. A public
  `analyze_recording_parses` replay through `#[path = "notes.md"]` recorded
  two 900,053-byte structural scans of the same header, one during
  capture and one during module discovery, and one documentation parse.
  The alias and matcher fixture claims still hold.
- The placement summary also described the fence decision at any size.
  The CLI kept the new-side `module_path_unknown` with an early closer
  and a 1.2 MiB body. Moving that closer past the window gave a new-side
  Cargo `analysis_limit_reached` for disk-only bytes, while with the object
  readable the full reader could establish a descendant. The bounded
  behavior was already disclosed in the detailed repair entry.
- The description of a closer outside the window implied that the
  documentation reader always emits a size limit. An unchanged guide
  with a 1,053,625-byte fenced header and an edited manifest emitted a
  documentation `analysis_limit_reached` in worktree, staged, and commit
  comparisons with LF. Replacing the opening LF with lone CR removed
  the limit on both sides. The same comparison with a bad UTF-8 byte
  before the closer suppressed the usual `malformed_document` diagnostic.

## Implementation of Review Findings #14

> **started at:** 2026-11-29T16:08:24-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-14.md'
- this is iteration 14 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-10 through review-13 repairs are uncommitted in the working tree; this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R14-F1 | Markdown header scans repeatedly read past lone carriage returns | fixed | every child below verified; `line_end` uses `memchr2` and stops at the first CR or LF (one byte of lookahead after a CR); `HeaderScan` records examined extent (`scanned`) and total search work (`searched`) |
| R14-F1.1 | Disk capture (unpinned, pinned) of 48 CR guides, closed/unclosed/four-dash → linear terminator search, same effects and bounds | fixed | 48 × 947 KiB lone-CR guides, worktree user CPU s (saved / regressed / after): unclosed 2.58 / 18.31 / 1.79, divider 2.60 / 18.37 / 1.79, closer after padding 3.33 / 19.12 / 2.45; pinned within 0.05 s; saved scanner-run JSON agrees, and the final build changes the late-closer diagnostic line and column only; `frontmatter_unclosed_lone_cr_search_is_linear` |
| R14-F1.2 | Staged and committed object capture of CR guides → object reuse kept, linear scan | fixed | staged and commits: unclosed 0.13 / 0.43 / 0.09, divider 0.10 / 0.43 / 0.08, closer after padding 0.81 / 1.09 / 0.75; the final build changes the late-closer diagnostic line and column only |
| R14-F1.3 | Full-cache alias, exact rename, dispatcher, matcher → one selection, one YAML read, linear | fixed | orchestrator replay, staged, 969,760-byte unclosed CR guide: `.txt` + `.md` alias 0.07 / 0.37 / 0.03 s, exact rename `.txt` → `.md` 0.07 / 0.37 / 0.03 s, JSON byte-identical; `document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher` keeps one selection and one parse |
| R14-F1.4 | Cargo Markdown module gate, full bytes and header fallback → same decisions, linear in both scanner calls | fixed | orchestrator replay of the public `notes.md` module shape with an 882 KB closed lone-CR envelope: disk-only 0.18 / 0.86 / 0.13 s, staged 0.19 / 0.86 / 0.12 s, JSON byte-identical (same `module_path_unknown` limit, old placement kept); `document_header_fenced_markdown_*` pass |
| R14-F1.5 | Early close, mixed endings, LF/CRLF/unfenced controls → stop at first LF or CR (one byte for CRLF), keep fast controls | fixed | mixed CR run then LF body worktree 2.73 / 6.44 / 2.30 s; short closed CR header 1.54 / 1.57 / 1.57 s; `frontmatter_lone_cr_closing_line_stops_the_search` (scanned = header + 1 for lone-CR and CR-then-LF bodies); LF closed 1.53 / 1.57 / 1.57, LF unclosed 2.59 / 1.67 / 1.79, LF divider 2.58 / 1.66 / 1.79 (dev-only `memchr` cost, decision recorded in Progress); unfenced first line still bypasses the closing search |
| R14-F1.6 | Work measurement and in-memory snapshot → counter measures actual search work so the regression fails a test | fixed | `frontmatter_line_search_matches_the_character_decoder` asserts `(scanned, searched)` against an independently computed first-terminator extent; `document_header_lone_cr_header_scan_stops_at_the_closing_line` (public `analyze_recording_parses`, four modes) asserts every `DocumentHeader` record is header + 1; all five targeted tests failed with the old `line_end` swapped in (unit bound reported 12,593,091,213 searched bytes for a 1,052,672-byte window) |
| R14-F2 | A lone carriage return can hide a frontmatter limit or diagnostic | fixed | every child below verified; `opens_with_fence` uses the first `line_spans` line (LF, CRLF, lone CR) as `extract_frontmatter_block` does; the `str::lines`-only lone-CR `Undecided` branch and `lines_first_is_fence` were removed |
| R14-F2.1 | Oversized closed guide with LF, CRLF, CR opener + LF, all CR, BOM + CR, all modes → same scoped size limit | fixed | `document_header_window_cut_{lf,crlf,lone_cr_opener,lone_cr,bom_lone_cr}_is_a_limit` (worktree, staged, commits): `analysis_limit_reached` both sides at byte 0, no candidate; the three lone-CR shapes failed before (`left: []`) |
| R14-F2.2 | Invalid UTF-8 before closer with same opener shapes → `malformed_document` at the invalid byte | fixed | `document_header_invalid_byte_and_complete_controls_for_every_ending`: `malformed_document` both sides at the invalid byte for all five shapes, and at written line 3 after R14-F3; lone-CR opener reported nothing before |
| R14-F2.3 | Complete extraction and decidable bounds controls → preserved | clean | same test adds all five endings for the slack overflow (size limit), bad byte after a valid closer (effects kept), short unclosed file and unrepeated near-miss (nothing reported); LF forms kept by `document_header_large_body_keeps_effects_in_every_mode` and `documentation_kept_header_reads_like_the_whole_window` |
| R14-F2.4 | Side-specific matcher, changed-file row, JSON/plain → limit/diagnostic on affected side, good effect kept, exit 0 | fixed | `document_header_lone_cr_cut_is_reported_on_the_affected_side_only` (commit mode both directions, oversized and invalid-byte): good side keeps effect and `markdown_frontmatter` row, record on bad side only, outcome completed; CLI `loaders_lone_cr_frontmatter_past_the_header_bound_is_a_limit_in_json_and_plain`: JSON limit, plain names `docs/cr.md`, exit 0, and it failed with the old fallback |
| R14-F2.5 | Cargo closed-envelope check and native config loaders → unchanged | clean | `opens_closed_envelope` maps `Absent` and `Undecided` the same way, so removing the branch does not change the Cargo gate; `document_header_fenced_markdown_*` pass; TOML, JSON, and YAML loaders have no fence fallback. Sibling fixed in the same class: `\r\r---` (blank lone-CR first line) previously gave a false size limit, now nothing (`document_header_blank_lone_cr_line_before_a_fence_opens_nothing`, failed before) |
| R14-F3 | Structured report locations count lone carriage returns as text | fixed | every child below verified; `Position::at` ends lines at LF, CRLF (once), and lone CR, keeping byte offsets and scalar-value columns; unit tests in `lib/src/report/tests.rs` |
| R14-F3.1 | Frontmatter field and element spans with lone CR → written line and column | fixed | `line_endings_locate_structured_findings_on_their_written_lines`: lone-CR `kind` 1:24 → 3:7, list element 6:5, unresolved target 7:5, whole field 3:15, all equal to LF with bytes shifted only by endings; valid declaration matches both sides |
| R14-F3.2 | Fenced YAML loader and UTF-8 cut locations → actual line boundaries | fixed | same test: fenced duplicate key 4:1, tag 3:9, second document 3:1, malformed YAML 3:1 for every ending; `line_endings_mixed_utf8_cut_is_located_on_its_written_line` 2:29 → 3:16 |
| R14-F3.3 | Native JSON and YAML change locations and diagnostics (JSON and plain) → authored locations | fixed | same test: JSON `count` 3:12 old and new, YAML `count` 2:1, JSON duplicate key 3:5, YAML tag 2:1 for LF, CRLF, CR; CLI `loaders_lone_cr_diagnostics_are_located_on_their_written_lines` (JSON and plain agree on line 3 / line 2 / line 3) |
| R14-F3.4 | Native TOML, Cargo manifest, lockfile → existing acceptance and rejection preserved | clean | `line_endings_toml_keeps_crlf_locations_and_rejects_lone_cr`: LF and CRLF scalar and dependency locations unchanged; lone CR still `malformed_document` from config and Cargo readers with no structured change. Decision: the rejection point moves from 1:(n+2) to 2:1 for the same byte (Progress) |
| R14-F3.5 | Other location sources (Rust, changed ranges, file paths, capture) → conventions kept | clean | `source/compare.rs` `SideView::position` uses its own LF-only index (rustc numbering) and never calls `Position::at`; `LineRange`/unassigned ranges from the same index; file and capture paths carry no line; comment added |
| R13-F1 | Fenced Markdown placement guidance omits the header window | fixed | every child below verified |
| R13-F1.7 | Report, diagram, limit definition, overview, caller-skill mirrors → state bounded decision and fallback | fixed | `docs/report.md` `module_path_unknown` row, diagram node, fence paragraph, new late-closer paragraph and `notes.md` example; `docs/overview.md` size bounds: a closer within 1 MiB plus 4 KiB decides regardless of body size, a later closer follows the full-read rule; `just publish-skills` published `use-change-detection` with the qualified text |
| R13-F1.8 | Repository skill and full-reader source docs → state the recognition bound | fixed | repository skill invariant, `Snapshot::read` doc (`side.rs`), `capture/snapshot.rs` header-read comment, `opens_closed_envelope` and `opens_with_markdown_envelope` docs state the window and full-read fallback (comment-only diffs) |
| R13-F1.9 | Module and documentation controls → original outcomes preserved | clean | `cargo nextest … -E test(/fenced_markdown|module_path|document_header/)` 47 passed; full `just test` 835 passed |

### Progress

- starting the work on 'R14-F1 — Markdown header scans repeatedly read past lone carriage returns' at 16:09:52
        - defect class: a line-terminator search that looks for one terminator byte past an earlier, different terminator, so a later line restarts the search over bytes already examined and the work counter reports only the decoded line end
        - discovered: `line_end` used `BufRead::skip_until(b'\n')`, then looked for a CR before it; with lone-CR lines every `HeaderScan::closing` → `any_line` step re-read the rest of the window up to the next LF (or the window end). `scanned` was raised only to the decoded line end, so the lookahead was invisible to `Parser::DocumentHeader`. The character decoder `HeaderScan::line` already stops at the first CR or LF but also left its one-byte CRLF peek uncounted
        - changed: `line_end` now uses `memchr::memchr2(b'\n', b'\r', ..)` and returns how many bytes it examined (through the terminator, plus one byte after a CR); `HeaderScan::examine` raises `scanned` to that extent and adds it to a new `searched` sum; `HeaderScan::line` counts its CRLF peek the same way. `memchr = "2.7"` added to `lib/Cargo.toml` (already locked at 2.8.0 via tree-hugger) and to `docs/dependencies.md`. Doc comments on `header_len`, `HeaderScan`, `any_line`, and `line_end` and the skill's "Markdown is header-only" invariant now say where each search stops and what the counter covers. `Envelope`, `header_len`, `header_scan`, and `opens_closed_envelope` decisions are unchanged
        - counter semantics: `scanned` (what `Parser::DocumentHeader` records) now includes the byte after a lone CR and the rest of a line holding an invalid byte (the terminator search always read those; the old count did not). Existing bounds adjusted in `documentation_kept_header_reads_like_the_whole_window`: "lone cr" and the lone-CR near-miss allow `len + 1`, "near-miss cut by invalid utf-8" 35 → 38. `frontmatter_line_search_matches_the_character_decoder` keeps line-result equivalence from every offset, asserts `(scanned, searched)` equals an independently computed first-CR-or-LF extent, and equals the decoder's counts whenever the examined bytes are valid UTF-8
        - tests added: `frontmatter_lone_cr_closing_line_stops_the_search` (unit; lone-CR body and CR-then-LF body behind `---\r…\r---\r`: scanned = header + 1, searched = header + 3), `frontmatter_unclosed_lone_cr_search_is_linear` (unit; unclosed lone-CR opener over the 1 MiB + 4 KiB window: searched ≤ window + lone CRs), `document_header_lone_cr_header_scan_stops_at_the_closing_line` (L1, public `analyze_recording_parses`, worktree/pinned/staged/commits: one effect, the documentation parse is exactly the header, every `DocumentHeader` record is exactly header + 1 bytes)
        - red check: with the pre-repair `line_end` swapped in (reporting the bytes `skip_until` examined), all five targeted tests failed, including the unit linear bound (`searched 12593091213 of a 1052672-byte window`) and the L1 scan length; restored and all passed
        - sibling sweep: `HeaderScan::line` (first line and `lines_first_is_fence`) per-character, stops at first CR/LF: clean, peek now counted; `any_line`/`closing`: fixed; `opens_with_fence` (`str::lines` once per `read_document`, linear; R14-F2 owns the fallback): no change; `read_document`'s `ends_with` check O(1); `Payload::second_document_marker`/`yaml_loader` `line_spans` and `json_loader::byte_at` single linear passes; `source/compare.rs` LF index single pass; `report.rs` line/column (R14-F3 owns): untouched; capture (`side.rs` `DocumentHeader::of`/`of_vec`/`of_unpinned`/`of_captured`, `capture/snapshot.rs`, `capture/worktree.rs`) call only `header_len`: fixed through the shared scanner; Cargo gate (`cargo/targets.rs` → `opens_closed_envelope`) uses the same `HeaderScan::envelope`: both of its scans (capture + gate) are now linear, not deduplicated
        - measured (`/tmp/r14-bench/bench.sh`, 48 × ~947 KiB guides, dev CLI, user CPU s; "regressed" = current tree with the pre-repair `line_end`, "before" = `/tmp/r13-bench/change-before`): cr-unterminated worktree 2.58 / 18.31 / 1.79, pinned 2.62 / 18.28 / 1.79, staged 0.13 / 0.43 / 0.09, commits 0.13 / 0.43 / 0.09; cr-divider worktree 2.60 / 18.37 / 1.79, pinned 2.58 / 18.28 / 1.79, staged and commits 0.10 / 0.43 / 0.08; cr-late (closer after the CR padding) worktree 3.33 / 19.12 / 2.45, pinned 3.33 / 18.96 / 2.45, staged and commits 0.81 / 1.09 / 0.75; mixed (CR run, closer, LF body) worktree 2.73 / 6.44 / 2.30, pinned 2.73 / 6.45 / 2.30, staged and commits 0.73 / 0.79 / 0.71; cr-closed and early (short closed CR header) 1.54 / 1.57 / 1.57 worktree, 0.08 staged and commits throughout. LF controls: closed 1.53 / 1.57 / 1.57, unterminated 2.59 / 1.67 / 1.79, divider 2.58 / 1.66 / 1.79 worktree (pinned the same, staged and commits ≤ 0.13). Load averages 3.4–11.7 (1 min). The 36 outputs under `out/before`, `out/regressed`, and `out/after` are byte-identical for those scanner runs. On the later final build, eight CR-late and mixed reports have corrected line and column positions for the same diagnostic bytes. Footprints remained comparable
        - open: LF unterminated/divider are ~0.1 s (≈6 %) slower than the regressed binary (still ~0.8 s faster than before), because the `memchr` crate is unoptimized in the dev profile while std's `memchr` behind `skip_until` is prebuilt optimized; a `[profile.dev.package.memchr] opt-level` override would close it but is a root `Cargo.toml` change, not made
        - verified: `cargo nextest run -p change-detection --features test-fixtures -E 'test(/frontmatter|document_header|header|documentation::|parse_sharing/)'` 91 passed; `just lint` in `change-detection/` clean
        - orchestrator decision: keep `memchr2` without a workspace `[profile.dev.package.memchr]` override. Alternatives were (a) that override, which changes the dev fingerprint of every crate built on `memchr` across the workspace for a dev-only 0.1 s, and (b) caching a lookahead LF position, which is linear but reads past the first terminator and contradicts R14-F1.5's stop rule. The LF cost stays about 31 % below the pre-repair saved binary, and release builds optimize `memchr`
- work completed for 'R14-F1 — Markdown header scans repeatedly read past lone carriage returns' at 16:37:11
- starting the work on 'R14-F2 — A lone carriage return can hide a frontmatter limit or diagnostic' at 16:37:11
        - defect class: an incomplete-read fallback decides whether a frontmatter opener was present with a different line boundary than the complete-block extractor, so the same opener counts as absent once the closer is unreadable
        - discovered: `opens_with_fence` (the `read_document` fallback used when `extract_frontmatter_block` finds no closed block and the read was cut by the window, a non-`complete` prefix, or invalid UTF-8) took `str::lines().next()`, which splits on LF only; `extract_frontmatter_block` splits with `line_spans` (LF, CRLF, lone CR). So `---\r…` with an unreadable closer read as "no opener" and lost `FrontmatterTooLarge` (or `Malformed` at the invalid byte). Sibling instance: `HeaderScan::envelope` kept an `Undecided` branch (`run.is_empty() && first.lone_cr && lines_first_is_fence`) only to mirror `str::lines` joining blank lone-CR lines, so `\r\r---\n…` with no closer in the window kept the whole window and the old fallback reported a false `analysis_limit_reached` for a document the extractor says has no frontmatter
        - changed (`lib/src/documentation/frontmatter.rs`): `opens_with_fence` now takes the first line from `line_end` (the same LF/CRLF/lone-CR boundary as `line_spans`), strips an optional BOM, and trims to `---`; the invalid-byte → `Malformed` at the invalid byte, window cut → `FrontmatterTooLarge` at start, complete file → no frontmatter split and the four-dash near-miss decision are unchanged. Removed the lone-CR `Undecided` branch, `HeaderScan::lines_first_is_fence`, and the now-unread `ScannedLine::lone_cr` field (and its slot in the unit-test `parts` tuple); `envelope`'s `could_open` comment now names the shared boundary. `header_len`'s doc ("split and trim exactly as `extract_frontmatter_block` and `opens_with_fence`") is accurate again and kept. `ANALYZER_VERSION` was already bumped 5 → 6 in this unreleased cycle; not bumped again
        - contract change in `documentation_kept_header_reads_like_the_whole_window` (`lib/src/documentation/tests.rs`): "cr-joined fence" (`\r---\n` + body) was `kept: None` (whole window), `scanned: Some(6)`; renamed "blank lone-cr line then fence" with `Some(0)`, `Some(2)` (the CR plus its lookahead byte) because a lone CR ends the blank first line for the extractor, so nothing opens; added "blank lone-cr lines then fence" (`\r\r---\n…`) with the same expectation
        - tests added (`lib/tests/l1/document_headers.rs`, public `analyze` in worktree, staged, and commit modes, one repository per test): `document_header_window_cut_{lf,crlf,lone_cr_opener,lone_cr,bom_lone_cr}_is_a_limit` (R14-F2.1 at `summary` = 1,052,672 bytes, closer past the window, plus the R14-F2.3 slack control at 1 MiB + 16: `analysis_limit_reached`, side both, start byte 0, no candidate, no diagnostic); `document_header_invalid_byte_and_complete_controls_for_every_ending` (R14-F2.2 `malformed_document`, side both, at the invalid byte's offset, for all five shapes; R14-F2.3 controls per shape: bad byte after a valid closer keeps old and new effects, short valid unclosed and unrepeated four-dash guides report nothing); `document_header_lone_cr_cut_is_reported_on_the_affected_side_only` (R14-F2.4, commits forward and reversed for the oversized and invalid lone-CR guides: good-side effect, `markdown_frontmatter` file row, limit or diagnostic on the bad side only, completed); `document_header_blank_lone_cr_line_before_a_fence_opens_nothing` (sibling: `\r\r---` with a closer past the window and a closed `\r---` block report no limit, diagnostic, or effect). CLI: `loaders_lone_cr_frontmatter_past_the_header_bound_is_a_limit_in_json_and_plain` (`cli/tests/l1/loaders.rs`: JSON limit at `docs/cr.md` byte 0, plain names `analysis_limit_reached in documentation` and `docs/cr.md`, exit 0). Assertions use byte offsets, not line/column, leaving R14-F3 to the other agent
        - red check: before the fix, the LF and CRLF window-cut tests passed; the lone-CR opener, all lone CR, and BOM plus lone CR window-cut tests, the invalid-byte test (first failure `cr opener`, no diagnostic), and the side-specific test (no limit on the new side) failed. The CLI test failed with only the old `opens_with_fence`. The blank-lone-CR test failed with the old `opens_with_fence` and the old `Undecided` branch reconstructed (false limit). All pass after the fix
        - sibling sweep (`grep` for `.lines()`, `split('\n')`, `find('\n')`, LF byte scans in `lib/src`, `cli/src`): `frontmatter.rs` `opens_with_fence` fixed; `HeaderScan::envelope` lone-CR `Undecided` branch removed; `read_document`'s `ends_with(['\n', '\r'])` cut check already handles CR: clean; `config/yaml_loader.rs` `second_document` uses `line_spans`: clean; `config/json_loader.rs` `byte_at` counts `\n` to match serde_json's LF-only line numbers, not a fence decision: clean; `report.rs` `Position::at` LF-only line count: R14-F3, untouched; `source/compare.rs` `SideView::new` LF-only `line_starts` for Rust declaration lines: a line-number site of the R14-F3 location class, not a fence decision, left to R14-F3; `cli/src` `'\n'` uses are output formatting: clean
        - R14-F2.5: `cargo::targets::walk` → `opens_closed_envelope` maps both `Absent` and `Undecided` to "not closed", so removing the `Undecided` branch does not change the Cargo gate; the TOML, JSON, and YAML native loaders have no Markdown fence fallback (no `---`/frontmatter reference outside the YAML loader's own document-marker scan): unchanged, and the `document_header_fenced_markdown_*` placement tests still pass
        - docs: `docs/report.md` and `docs/overview.md` state the 1 MiB limit and its first-line location without naming line endings, so they now hold for lone CR as written; no change
        - verified: `cargo nextest run -p change-detection --features test-fixtures -E 'test(/frontmatter|document_header|documentation::/)'` 88 passed (each new library test 0.25–0.40 s); `cargo nextest run -p change-detection-cli -E 'test(/loaders_lone_cr_frontmatter/)'` passed (1.23 s); `just lint` in `change-detection/` clean
- work completed for 'R14-F2 — A lone carriage return can hide a frontmatter limit or diagnostic' at 16:58:00
- starting the work on 'R14-F3 — Structured report locations count lone carriage returns as text' at 16:58:00
        - defect class: a byte offset is turned into a user-visible line and column with an LF-only line counter for input whose reader accepts lone CR as a line break
        - discovered: `report::Position::at` is the only byte-to-position conversion for structured text; every config (`config::span_of`, `locate`), Cargo (`cargo/shape.rs` → `span_of`), and frontmatter (`Payload::span`/`point`, cut `Span::starting_at`) location goes through it via `Span::of`/`Span::starting_at`. `source/compare.rs` `SideView::position` builds its own LF-only `line_starts` and never calls `Position::at`; `LineRange`/`UnassignedRange` come from the same LF index and the Rust diff hunks; file paths and capture diagnostics carry no line. `config/json_loader.rs` `byte_at` maps serde_json's LF-only `line`/`column` to a byte and is correct as is. The CLI plain renderer prints `span.start.line:column` and computes nothing
        - changed (`lib/src/report.rs`): `Position::at` walks `memchr2_iter(b'\n', b'\r')` over the prefix; LF, a CR not followed by LF, and the LF of a CRLF each end one line. Byte, char-boundary clamping, and scalar-value columns unchanged; a byte between CR and LF stays on the CR's line one column past it. `Position` and `Position::at` docs updated; new unit tests `lib/src/report/tests.rs` (`position_lf_crlf_and_lone_cr_each_end_one_line`, `position_between_cr_and_lf_stays_on_the_cr_line`, `position_clamps_to_a_char_boundary_and_keeps_the_byte`)
        - changed (`lib/src/source/compare.rs`): comment at `SideView::new` recording that Rust lines stay LF-only to match rustc (R14-F3.5); no behavior change
        - decision: TOML keeps its rejection of lone CR unchanged; its malformed-document diagnostic (toml reports one byte past the first lone CR) now reads 2:1 instead of 1:(len+2), because the shared rule puts that byte at the start of the next written line. No separate LF-only path was kept for TOML (one rule for structured text); LF and CRLF TOML locations are unchanged
        - tests added (`lib/tests/l1/line_endings.rs`, registered in `main.rs`): `line_endings_locate_structured_findings_on_their_written_lines` (R14-F3.1–.3, one commit comparison, each fixture in LF/CRLF/CR: guide `kind` 3:7, element `42` 6:5, unresolved target 7:5, whole wrong `blast_radius` 3:15, fenced duplicate 4:1, tag 3:9, second document 3:1, malformed 3:1, JSON `count` old/new 3:12, YAML `count` 2:1, JSON duplicate key 3:5, YAML tag 2:1; every ending equals the LF line/column with bytes shifted by its line endings; the valid declaration matches on both sides); `line_endings_mixed_utf8_cut_is_located_on_its_written_line` (LF opener then CR lines: 3:16, byte 32); `line_endings_toml_keeps_crlf_locations_and_rejects_lone_cr` (R14-F3.4: scalar `count` 2:1 at byte 11/12 for LF/CRLF, typed `serde = 5` dependency change at line 7 for LF/CRLF, CRLF diagnostics equal LF's line/column; CR: `malformed_document` on both sides for config and Cargo readers of `conf/scalar.toml`, `Cargo.toml`, `Cargo.lock`, no config or dependency change). CLI `loaders_lone_cr_diagnostics_are_located_on_their_written_lines` (JSON duplicate key line 3, YAML tag line 2, frontmatter `kind_invalid` line 3, JSON and plain `path:line:column` agree)
        - tests strengthened (`lib/tests/l1/document_headers.rs`): `document_header_invalid_byte_and_complete_controls_for_every_ending` and `document_header_lone_cr_cut_is_reported_on_the_affected_side_only` now also assert the invalid byte at 3:14 (new helper `malformed_line_column`)
        - before the fix: lone-CR cases failed as reported (CR guide/config collapsed to line 1, e.g. JSON `count` 1:29, guide `kind` 1:24; mixed cut 2:29; TOML 1:12/1:13/1:11; CLI JSON duplicate key 1:34); LF and CRLF already passed. After: all pass; no existing test expectation changed
        - docs: `docs/report.md` "Paths and locations" states what ends a line for structured text and for Rust; `docs/change-report-v1.schema.json` `position` description says the same (no shape change). `ANALYZER_VERSION` stays 6, covered by the uncommitted 5 → 6 bump in this cycle. The caller skill transcludes `report.md` whole; `just publish-skills` not run
        - verified: `cargo nextest run -p change-detection --features test-fixtures -E 'test(/report|config|robustness|frontmatter|document_header|line_endings|analysis|cargo_identity|declaration_spans|documentation|source::|manifest_regions|rename_routing/)'` 498 passed (slowest 3.93 s, new tests ≤ 0.25 s); `cargo nextest run -p change-detection-cli -E 'test(/loaders/)'` 20 passed (new test 1.15 s); `just lint` clean for both crates
        - orchestrator decision: one line rule for all structured text. The alternative was a TOML-only LF counter, which would keep TOML's lone-CR rejection at 1:(n+2) instead of 2:1. TOML rejects every lone CR and its byte offset is unchanged, so the single rule moves only the location of that rejection and matches how editors show the file
- work completed for 'R14-F3 — Structured report locations count lone carriage returns as text' at 17:23:55
- starting the work on 'R13-F1 — Fenced Markdown placement guidance omits the header window' at 17:23:55
        - defect class: documentation promises a bounded structural classification unconditionally, without the window that limits it and the fallback outside it
        - verified (R13-F1.7–.9, code agrees with the finding): `cargo/targets.rs` `walk` calls `opens_with_markdown_envelope` before the read outcome; it applies `opens_closed_envelope(bytes, true)` to full bytes, or to `read_header` when the full read is `TooLarge`/failed. `HeaderScan::new` caps every scan at `MAX_DOCUMENT_HEADER_BYTES`, so a closer past 1 MiB plus 4 KiB is `Undecided` (three dashes) or `Absent` (unrepeated near-miss) and returns `false`. Then disk-only bytes past the window are `TooLarge` (`of_captured` keeps only the prefix) → `analysis_limit_reached`; a pinned blob within 8 MiB returns `Bytes` and is parsed as Rust. A closer inside the window declines the route regardless of body size, including past 8 MiB through `read_header`
        - changed docs: `docs/report.md` `module_path_unknown` limit row (window bound and fallback); "Limits and diagnostics" lead-in ("not recognized as fenced Markdown"), Mermaid decision node ("closed within the first 1 MiB plus 4 KiB?"), the "Fenced Markdown is never Rust" paragraph (scan examines only the header window; decision independent of body length when the closer is inside it), a new paragraph on a closer past the window (full-read table applies; documentation reader's separate size limit for `---`, no frontmatter for a late four-dash repeat), and the `notes.md` example extended with the 1.2 MiB late-closer case per read source; `docs/overview.md` "Size bounds" bullet (window-bounded promise, later closer follows the full read)
        - changed comments only (R13-F1.8): `.claude/skills/change-detection/SKILL.md` "Markdown is header-only" invariant (recognition bound, fallback per read source, separate documentation limit); `lib/src/side.rs` `Snapshot::read` doc; `lib/src/capture/snapshot.rs` `Source::Header` read comment; `lib/src/documentation/frontmatter.rs` `opens_closed_envelope` doc; `lib/src/cargo/targets.rs` `opens_with_markdown_envelope` doc. `git diff` of the four source files shows comment lines only
        - caller skill: `docs/use-skills/use-change-detection/` only transcludes `cli.md`, `overview.md`, `report.md`; its `SKILL.md` restates nothing about the fence decision. `just publish-skills` succeeded; the installed `~/.claude/skills/use-change-detection/report.md` and `overview.md` carry the qualified wording. Grep for unqualified statements (`whatever its size`, `at any size`, `module_path_unknown`) leaves only documentation-header retention statements, which are correct
        - verified (R13-F1.9): `cargo nextest run -p change-detection --features test-fixtures -E 'test(/fenced_markdown|module_path|document_header/)'` 47 passed; `just lint` clean for both crates
- work completed for 'R13-F1 — Fenced Markdown placement guidance omits the header window' at 17:30:16
        - orchestrator replays after all repairs (dev CLI, user CPU s, saved `/tmp/r13-bench/change-before` / `/tmp/r14-bench/change-regressed` (old `line_end`) / final build; load 9–10): R14-F1.4 `notes.md` module shape with an 882 KB closed lone-CR envelope, disk 0.18 / 0.86 / 0.13 and staged 0.19 / 0.86 / 0.12; R14-F1.3 staged `.txt` + `.md` alias 0.07 / 0.37 / 0.03 and exact rename 0.07 / 0.37 / 0.03. Every JSON output is byte-identical across the three binaries
        - repository replay `change repo --base '75c6281ee^' --head 75c6281ee --json`: all 1,077,345 bytes byte-identical to the saved report for both the regressed and the final binary. Elapsed time was 57.4 s regressed and 58.3 s final (peak 409 MiB and 417 MiB) at load 4–8, against 26.83 s and 383.7 MiB in review 14. The saved regressed and final builds agree within noise on this run. This run alone does not establish the cause of the difference from review 14
        - the author committed the working tree during this run (`7b897a45d` code, docs, and tests; `8500bb55b` planning records). The final gates below ran on that same tree; only this log is uncommitted

### Completion Report

- Outcome **complete**. Elapsed duration 1 h 32 min (16:08:24 → 17:39:29).
- Parent findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R14-F1, R14-F2, R14-F3, R13-F1).
- Instance rows: 19 total = 14 fixed + 5 clean (R14-F2.3, R14-F2.5, R14-F3.4, R14-F3.5, R13-F1.9). Every row has verification evidence, and no finding or instance ID is open.
- R14-F1: the closing-line search finds the first CR or LF in one `memchr2` pass. The work counter records the bytes the search examined, so the earlier quadratic search fails three new tests.
        - Lone-CR worktree runs dropped from 18.3–19.1 s to 1.79–2.45 s, below the saved pre-repair binary's 2.58–3.33 s.
        - Object, alias, rename, and Cargo-gate routes keep the linear search. The alias and Cargo-gate reports are byte-identical. The CR-late and mixed guide reports on the final build reflect the repaired diagnostic coordinates.
        - The LF controls stay 0.7–0.8 s below the saved binary. They run about 0.1 s above the regressed tree because `memchr` is unoptimized in dev builds. I kept that rather than add a workspace profile override; the decision is recorded under Progress.
- R14-F2: the incomplete-read fallback recognizes an opener at the extractor's own first-line boundary.
        - Lone-CR, BOM-plus-CR, and CR-opener guides now get the size limit, or `malformed_document` at the invalid byte, on the affected side, and the good side keeps its effect.
        - A sibling instance in the same class was fixed: blank lone-CR lines before `---` no longer produce a false size limit.
- R14-F3: `Position::at` ends lines at LF, CRLF, and lone CR for frontmatter, JSON, YAML, and TOML locations. Rust keeps rustc's LF-only numbering, through its own index.
        - Decision: TOML's lone-CR rejection now reads 2:1 for the same byte offset. It is in the ledger only.
- R13-F1: the report, overview, repository skill, and source docs say that the fence decision holds when the closer falls within 1 MiB plus 4 KiB. A later closer follows the full-read rule. The caller skill was republished.
- No author decisions need human review.
- Changed files (all in commit `7b897a45d`)
        - R14-F1: `change-detection/lib/src/documentation/frontmatter.rs`, `lib/src/documentation/frontmatter/tests.rs`, `lib/src/documentation/tests.rs`, `lib/tests/l1/document_headers.rs`, `lib/Cargo.toml` (`memchr`), `Cargo.lock`, `docs/dependencies.md`, `.claude/skills/change-detection/SKILL.md`
        - R14-F2: `lib/src/documentation/frontmatter.rs`, `lib/src/documentation/frontmatter/tests.rs`, `lib/src/documentation/tests.rs`, `lib/tests/l1/document_headers.rs`, `cli/tests/l1/loaders.rs`
        - R14-F3: `lib/src/report.rs`, `lib/src/report/tests.rs` (new), `lib/src/source/compare.rs` (comment), `lib/tests/l1/line_endings.rs` (new), `lib/tests/l1/main.rs`, `lib/tests/l1/document_headers.rs`, `cli/tests/l1/loaders.rs`, `docs/report.md`, `docs/change-report-v1.schema.json`
        - R13-F1: `docs/report.md`, `docs/overview.md`, `.claude/skills/change-detection/SKILL.md`, comments in `lib/src/side.rs`, `lib/src/capture/snapshot.rs`, `lib/src/documentation/frontmatter.rs`, and `lib/src/cargo/targets.rs`; `use-change-detection` republished
        - Iteration records: `log.md`, `review-14.md` (frontmatter only)
- Final verification on macOS, run with no subagent active
        - `just test` in `change-detection/` passed 835 of 835 L1 tests in 24.202 s of nextest time, with 0 skipped and none at or above 5 s (load 12.5 at start). This verifies every row.
        - `just lint` passed for both crates, `just check-tier-coverage change-detection` reported 0 stranded tests, and `git diff --check` passed.
- No Windows cross-check was run. The changes are a byte scanner, a line counter, and the `memchr` crate, which is portable, with no path, filesystem, or OS-specific code.
- No performance measurement was deferred.

### Record corrections, 2026-11-29 (review 15)

- The completion summary counted 21 child rows. The finding ledger contains
  19 child rows, 14 marked fixed and five marked clean. I counted the child
  IDs in the four parent groups and checked each one in review 15.
- The final-build summary generalized byte equality from the earlier scanner
  replays. I rebuilt the dev CLI, verified it matched the saved final
  executable, and replayed the 36 saved commands. Twenty-eight JSON reports
  match the saved scanner outputs byte for byte. The eight CR-late and mixed
  reports keep the same effects and diagnostics at the same byte ranges, with
  corrected line and column coordinates. For example, the diagnostic starting
  at byte 22,332 now starts at line 296, column 1. I compared every diagnostic
  byte range and the remaining JSON fields with each of the three saved sets.
  The saved alias and module-gate reports remained byte-identical.
- The invalid UTF-8 verification in R14-F2.2 used a malformed byte before a
  closer. Direct worktree, staged, and commit runs show that a complete short
  file ending halfway through a UTF-8 character instead receives the size
  limit. Review 15 records this separate shape as R15-F1.

## Implementation of Review Findings #15

> **started at:** 2026-11-29T17:51:47-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-15.md'
- this is iteration 15 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-10 through review-14 repairs are committed (`7b897a45d` and earlier); this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R15-F1 | A short Markdown header ending mid-character reports a size limit | fixed | every child below verified; `read_document` now treats an incomplete final UTF-8 sequence as invalid when the decoded window is the whole file (`error_len().is_some() \|\| !truncated`), so both incomplete-read branches emit the located diagnostic; a sequence cut by the window or by a non-complete prefix stays the size limit |
| R15-F1.1 | Short guide whose `summary` ends at `E2 80`, no closer; LF, CRLF, CR, mixed opener; disk-only, pinned, staged, commits → `malformed_document` at the first byte of the unfinished character | fixed | `document_header_partial_character_at_end_of_file_is_malformed_for_every_ending` (5 endings × worktree, staged, commits): `malformed_document` both sides at the `E2` byte, 3:10, no limit; `…_is_malformed_in_every_mode` adds disk-only and pinned worktree; before the fix both observed `[]` against `[(Both\|New, 44)]`; orchestrator CLI probe of a 42-byte LF guide: one diagnostic at 3:10, byte 40, exit 0, outcome completed |
| R15-F1.2 | Apparent closing `---` followed directly by `E2 80` at end of file, same endings and modes → malformed-header diagnostic at the bad byte | fixed | same two tests: closing `---` followed directly by `E2 80` at end of file → `malformed_document` at the `E2` byte, 3:4, no limit, for every ending and mode; failed before the fix |
| R15-F1.3 | Controls: ordinary invalid byte before closer (3:12), true window cut through a complete em dash (limit 1:1), complete em dash with and without closer, incomplete em dash after a terminated closer, capture keeps whole small prefix → outcomes kept | clean | `document_header_partial_character_controls_for_every_ending` (5 endings × 3 modes, passes with and without the fix): em dash straddling the window end of an oversized guide → `analysis_limit_reached` both sides at byte 0, no diagnostic; completed `E2 80 94` without closer → nothing; with closer → effect kept; `E2 80` after a terminated closer → effect kept; ordinary `\xff` before closer still located by `document_header_invalid_byte_and_complete_controls_for_every_ending`; unit `documentation_partial_character_at_end_of_file_is_malformed`: same bytes `complete: true` → Malformed at the `E2` offset, `complete: false` → `FrontmatterTooLarge` (failed before the fix); capture keeps the whole short undecided prefix, so `complete` is true there |
| R15-F1.4 | One-sided EOF damage, reversed commits, staged JSON and plain → good side keeps effect, Markdown row kept, located malformed diagnostic on damaged side in both formats, exit 0 | fixed | `document_header_partial_character_at_end_of_file_is_reported_on_the_affected_side_only` (LF unclosed and CR closer, commits forward and reverse): good side keeps effect and `markdown_frontmatter` row, diagnostic on the damaged side only at the `E2` byte, no limit (before: `[]`); CLI `loaders_partial_character_at_end_of_frontmatter_is_malformed_in_json_and_plain`: JSON `(new, 39, 3, 10)`, plain `[malformed_document] … docs/guide.md:3:10`, no guide limit, old-side effect kept, exit 0 (before: `[]`) |
| R15-F1.5 | Native TOML/JSON/YAML ending mid-character and the Cargo `.md` module gate → native `malformed_document` and bounded Cargo fallback kept | clean | `robustness::config_partial_character_at_end_of_file_is_malformed`: TOML, JSON and YAML ending in `E2 80` each give one path-scoped `malformed_document`, a `file_level` row and `structured_comparison_unavailable`, no size limit (whole-file decode, passes either way); Cargo gate: two rows added to `documentation_closed_envelope_matches_the_header_decision` (`---\nk: v\n---\xE2\x80` and an unclosed `summary: \xE2\x80`) → `opens_closed_envelope` false for complete and cut, so the bounded fallback is unchanged |

### Progress

- starting the work on 'R15-F1 — A short Markdown header ending mid-character reports a size limit' at 17:52:30
        - defect class: a UTF-8 decoder's "incomplete sequence" result is read as a read-window cut even when the bytes handed to the reader are the whole file, so damaged text at end of file is reported as an oversized header instead of a located malformed-input diagnostic
        - sweep of every `from_utf8` / `error_len` / `valid_up_to` site in `change-detection/lib/src` and `cli/src`: `read_document` (the one decision site, used by both incomplete-read branches), `HeaderScan::any_line` and `decode` (structural scans that only stop at the bad byte and decide no reason), native config loaders (whole-file `from_utf8`, already `malformed_document`)
        - repair delegated to one foreground subagent; the orchestrator then checked the diff and reran every gate
        - fix: in `read_document`, an incomplete final character is invalid when the decoded window is the whole file (`error_len().is_some() || !truncated`). Both incomplete-read branches (no closer, and an apparent closer ending at the decoded end) read that flag. A character cut by the window in a longer file stays the size limit. The inline comment states the corrected contract
        - sibling sites checked: `HeaderScan::any_line` and `decode` treat an incomplete character as a structural stop and choose no reason. `opens_closed_envelope` returns false for both EOF shapes, now pinned by unit rows. The native config, source, capture, Cargo and report decoders decode whole buffers, so an incomplete character there is already invalid. No further instance was found
        - tests added: 4 public tests in `lib/tests/l1/document_headers.rs`, 1 in `lib/tests/l1/robustness.rs`, 1 CLI test in `cli/tests/l1/loaders.rs`, plus a unit test and two `opens_closed_envelope` rows in `lib/src/documentation/tests.rs`. All five regression tests failed with the old line restored and pass with the fix
        - `ANALYZER_VERSION` 6 → 7, following the repository skill's rule for any change in what is reported. `docs/report.md` now gives version `7` and its examples use it. "Limits and diagnostics" gained the rule that frontmatter which is not valid UTF-8, including a file ending partway through a character, is `malformed_document` at the first bad byte, and only a character split by the window in a longer file is the size limit. The docs had never described this classification, so the sentence fills a gap and corrects no stale text. `just publish-skills` republished `use-change-detection` with the new text
        - performance replay (current dev CLI, `/usr/bin/time -l`, 48 LF unclosed guides at 947 KiB, load average 17): worktree 1.55 s user CPU against review 15's 1.79 s, staged 0.03 s against 0.09 s. The repair changes one boolean on the invalid-UTF-8 path and no scan work. The scanner work-count tests (`frontmatter_line_search_matches_the_character_decoder`, `document_header_lone_cr_header_scan_stops_at_the_closing_line`) still pass. Worktree peak footprint was 51.6 MiB (54,067,800 bytes), with each unclosed guide's whole window kept, which this change does not touch. Review 15 published no footprint for this fixture
        - orchestrator CLI probe of a 42-byte LF guide whose `summary: ` ends at `E2 80`, with `src/lib.rs` edited: exit 0, outcome completed, a single `malformed_document` for `docs/guide.md` on the new side at 3:10, byte 40, and the plain stderr line `docs/guide.md:3:10`. A first probe also showed a 1:1 diagnostic. It came from the probe's own empty `out.json`, written inside the scanned worktree, and is not a defect
- work completed for 'R15-F1 — A short Markdown header ending mid-character reports a size limit' at 18:25:30

### Completion Report

- Outcome **complete**. Elapsed duration 34 min (17:51:47 → 18:26).
- Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R15-F1).
- Instance rows: 5 total = 3 fixed (R15-F1.1, .2, .4) + 2 clean (R15-F1.3, .5). Every row has verification evidence, and no finding or instance ID is open.
- R15-F1: a short Markdown guide whose frontmatter ends partway through a UTF-8 character now reports `malformed_document` at the character's first byte, on the damaged side, in JSON and plain output. It no longer reports a false size limit. Window cuts, complete and post-closure controls, native loaders and the Cargo module gate keep their results.
- No author decisions need human review. The `ANALYZER_VERSION` bump follows the existing repository rule.
- Changed files
        - R15-F1 code: `change-detection/lib/src/documentation/frontmatter.rs`, `lib/src/report.rs` (`ANALYZER_VERSION`)
        - R15-F1 tests: `lib/src/documentation/tests.rs`, `lib/tests/l1/document_headers.rs`, `lib/tests/l1/robustness.rs`, `cli/tests/l1/loaders.rs`
        - R15-F1 docs: `change-detection/docs/report.md`; `use-change-detection` republished
        - Iteration records: `log.md`, `review-15.md` (frontmatter only)
- Final verification on macOS, run with no subagent active
        - `just test` in `change-detection/` passed 842 of 842 L1 tests (835 before this cycle) in 24.703 s of nextest time, with 0 skipped and none at or above 5 s. This verifies every row.
        - `just lint` passed for both crates. `just check-tier-coverage change-detection` reported 0 stranded tests, and `git diff --check` passed.
- No Windows cross-check was run. The change is one boolean in a byte decoder, with no path, filesystem, or OS-specific code.
- No performance measurement was deferred.

## Implementation of Review Findings #16

> **started at:** 2026-11-29T18:34:06-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-16.md'
- this is iteration 16 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-15 repair is uncommitted in this worktree; this run builds on it

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R16-F1 | Matching test-input facts are reported missing when both revisions resolve to one commit | fixed | every child below verified; `bind_test_input_facts` now marks every side whose `inventory_id` equals a supplied set's ID and emits `test_input_facts_stale` only when a set matched neither side; rule and coverage decisions stay in the per-side loop |
| R16-F1.1 | Commit comparison of two names for one commit, one (or two) supported fact sets with the shared inventory ID and empty coverage → both sides match | fixed | `analyze::analyze_test_input_facts_bind_both_sides_of_one_commit` (`main` vs tag `same`, equal IDs asserted, 1 and 2 copies of a supported empty-coverage set): no test-input limit; before the fix it failed with `[(TestInputFactsMissing, Some(New))]`. Unit `impact_test_inputs_one_set_binds_both_sides_with_one_identity`: relationships on `[Old, New]`, no findings; before: `[Old]` |
| R16-F1.2 | Report projection of that case → completed, zero files, zero readers, no test-input limit | fixed | same public test: outcome completed, `files` empty, zero `test_input` relationships, no test-input limit; schema-validated report |
| R16-F1.3 | Equal-identity fact set with an unsupported rule → `test_input_facts_unsupported` on both sides, no missing limit | fixed | same public test: unsupported rule gives `TestInputFactsUnsupported` on Old and New, no missing limit (previously unsupported Old + missing New by the same lookup) |
| R16-F1.4 | Unrelated ID → stale plus missing per side; facts omitted → both-sides missing (controls kept) | clean | same public test, controls on the equal-ID repo: unrelated ID → missing Old, missing New, stale; omitted facts → one `(Missing, Both)`. Also still covered by `analysis_test_input_facts_exact_stale_partial_and_missing` and unit `impact_test_inputs_absent_facts_are_missing_for_both_sides`; passed before and after |
| R16-F1.5 | Distinct-ID edited guide in committed, staged, worktree → one relationship per side, no limit (control kept) | clean | new `analyze::analyze_test_input_facts_bind_each_distinct_side_in_every_mode` (commits, staged, worktree; distinct IDs asserted): one relationship per side, no test-input limit; existing `analyze_binds_matching_test_input_facts_to_each_side` and the capture staging tests still pass |
| R16-F1.6 | Failed capture bypasses fact binding; CLI supplies no fact set (controls kept) | clean | `analyze_failed_comparisons_are_never_empty_successes` still passes; a failed capture returns at `lib.rs` before fact binding (the `Outcome::Failed` early return). The CLI builds `AnalysisRequest` without `test_input_facts`, so it cannot reach this lookup |
| R16-F2 | CLI guidance promises a test-input limit on failed captures | fixed | all four statements now say the limit applies to completed or partial reports and that a failed report has no limits; failed-report example unchanged; CLI tests pin both behaviors |
| R16-F2.1 | `docs/cli.md` "What you can do with a report" → limit stated only for reports that reach analysis | fixed | `docs/cli.md` "What you can do with a report": completed or partial reports carry the limit; a failed report (exit 1) has empty `limits` and diagnostics explaining the capture failure |
| R16-F2.2 | `docs/overview.md` "Limits" → same qualification | fixed | `docs/overview.md` "Limits" bullet qualified the same way |
| R16-F2.3 | `docs/report.md` "Relationships" → same qualification; failed-report example kept | fixed | `docs/report.md` test-input paragraph qualified and linked to the unchanged "A failed report" example |
| R16-F2.4 | `use-change-detection` caller skill source → same qualification, republished | fixed | `docs/use-skills/use-change-detection/SKILL.md` item 4 qualified; `just publish-skills` republished `use-change-detection`, and the installed copy contains the new sentence. CLI tests `cli::json_outside_git_emits_one_failed_report` (now asserts `limits == []` and `not_a_repository`) and `cli::json_in_a_clean_repository_completes` (now asserts exactly the both-sides `test_input_facts_missing` limit) pass |

### Progress

- starting the work on 'R16-F1 — Matching test-input facts are reported missing when both revisions resolve to one commit' at 18:37:40
        - defect class: a content identity that both captured sides can share is used as a unique key, so a lookup stops at the first side and the other side is treated as having no matching data
        - sweep of `inventory_id` consumers in `lib/src` and `cli/src`: `impact::bind_test_input_facts` (the only lookup that maps an identity to a side; `position` marks one side), `capture.rs` and `capture/identity.rs` (`comparison_id` hashes both IDs positionally and decides nothing per side), `lib.rs` report assembly (projects each side's ID into `FactSide` by position; no lookup). No other first-match lookup over sides exists
        - repair delegated to one foreground subagent; the orchestrator reviewed the diff, rewrapped the `bind_test_input_facts` docstring, and tightened the overview and caller-skill wording
        - fix: in `impact::bind_test_input_facts`, the `position` lookup became a loop that marks every side whose `inventory_id` equals the supplied ID; `test_input_facts_stale` is emitted only when nothing matched. The per-side `bind_side` loop is unchanged
        - guidance updated in the same change: `bind_test_input_facts` docstring, `TestInputFacts` and `SideTestInputFacts` docs in `lib/src/lib.rs`, the library paragraph in `docs/overview.md`, and the caller skill's `AnalysisRequest` sentence. A supplied set applies to both sides when both reported `inventory_id` values match the set's ID. Review 17 identified broader wording in the guidance.
        - tests added: public `analyze_test_input_facts_bind_both_sides_of_one_commit` and `analyze_test_input_facts_bind_each_distinct_side_in_every_mode` in `lib/tests/l1/analyze.rs`, unit `impact_test_inputs_one_set_binds_both_sides_with_one_identity`. With the old lookup restored, the equal-ID public test and the unit test failed; with the fix they pass (0.02–0.30 s each)
        - `ANALYZER_VERSION` stays 7: the 6 → 7 bump from cycle 15 is still uncommitted (`HEAD` reports 6), and this log's practice is one bump per uncommitted chain. If the cycle-15 and cycle-16 repairs are committed separately, bump to 8 in the second commit and update `docs/report.md`
        - no performance measurement applies: earlier measurements ran the CLI, which supplies no test-input facts and never reaches the changed loop; the loop is two iterations per supplied set
- work completed for 'R16-F1 — Matching test-input facts are reported missing when both revisions resolve to one commit' at 18:57:10
- starting the work on 'R16-F2 — CLI guidance promises a test-input limit on failed captures' at 18:57:20
        - defect class: documentation states an unconditional property of every report that holds only for reports that reached analysis, so a caller cannot tell an unavailable comparison from an analyzed one with unknown test-input coverage
        - sweep of `test_input_facts_missing` and "test-input facts" across `change-detection/README.md`, `docs/`, `cli/src`, and the repo skill `.claude/skills/change-detection`: the four statements the review named are the only unconditional claims; the schema enum, report examples, `render.rs` fixtures, and the `test_input` origin row describe completed reports and are accurate
        - code check: `lib.rs` returns a failed report before analysis (`Outcome::Failed` early return), while completed and partial outcomes both run fact binding, so the qualification is "completed or partial"
        - repaired by the orchestrator directly (four sentences and two test assertions; a subagent was not warranted)
        - tests: `cli::json_outside_git_emits_one_failed_report` now asserts empty `limits` and a `not_a_repository` diagnostic; `cli::json_in_a_clean_repository_completes` now asserts exactly the both-sides missing-facts limit. Both pass
- work completed for 'R16-F2 — CLI guidance promises a test-input limit on failed captures' at 18:59:40

### Completion Report

- Outcome **complete**. Elapsed duration 29 min (18:34:06 → 19:03).
- Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R16-F1, R16-F2).
- Instance rows: 10 total = 7 fixed (R16-F1.1, .2, .3, R16-F2.1–.4) + 3 clean (R16-F1.4, .5, .6). Every row has verification evidence, and no finding or instance ID is open.
- R16-F1: a supplied fact set now binds to every captured side with its inventory ID, so two revision names for one commit get no spurious missing limit, and an unsupported rule is reported as unsupported on both sides. Stale, absent, distinct-side, and failed-capture behavior is unchanged.
- R16-F2: the CLI guide, overview, report reference, and caller skill now say the missing-facts limit applies to completed or partial reports, and that a failed report has no limits.
- No author decisions need human review. Keeping `ANALYZER_VERSION` at 7 follows the existing one-bump-per-uncommitted-chain practice and is noted above.
- Changed files
        - R16-F1 code: `change-detection/lib/src/impact.rs`, `lib/src/lib.rs` (doc comments only)
        - R16-F1 tests: `lib/src/impact.rs` (unit), `lib/tests/l1/analyze.rs`
        - R16-F1 and R16-F2 docs: `change-detection/docs/overview.md`, `docs/use-skills/use-change-detection/SKILL.md` (republished)
        - R16-F2 docs: `change-detection/docs/cli.md`, `docs/report.md`
        - R16-F2 tests: `change-detection/cli/tests/l1/cli.rs`
        - Iteration records: `log.md`, `review-16.md` (frontmatter only)
- Final verification on macOS, run with no subagent active
        - `just test` in `change-detection/` passed 845 of 845 L1 tests (842 before this cycle) in 24.577 s of nextest time, with 0 skipped and none at or above 5 s. This verifies every row.
        - `just lint` passed for both crates. `just check-tier-coverage change-detection` reported 0 stranded tests, and `git diff --check` passed.
- No Windows cross-check was run. The change is a side-matching loop and documentation, with no path, filesystem, or OS-specific code.
- No performance measurement was deferred.

### Record correction, 2026-11-29 (review 17)

The progress entry described the shared fact set as applying when both sides
capture the same content. The match requires equal inventory IDs. A public
library replay used two distinct commits that point to the same Git tree. It
returned different inventory IDs and a new-side missing-facts limit when given
only the base ID. The branch and tag pointing to the same commit shared an ID
and accepted one set for both sides. [Review 17](review-17.md)

## Implementation of Review Findings #17

> **started at:** 2026-11-29T19:10:21-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-17.md'
- this is iteration 17 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-15 and review-16 repairs are uncommitted in this worktree; this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R17-F1 | Test-input guidance conflates identical file content with matching inventory IDs | fixed | every child below verified; all guidance now states the condition as equal reported `inventory_id` values, with the branch-and-tag positive example and distinct commits with one tree as the counterexample |
| R17-F1.1 | `docs/overview.md` "Using the library" → condition stated as equal reported `inventory_id` values; branch-and-tag positive example; distinct commits with one tree have distinct IDs | fixed | paragraph rewritten: a set applies to every side whose reported `inventory_id` equals its ID; sides share an ID only when they capture the same commit (branch and tag); an empty child commit, and a clean index or worktree versus `HEAD`, have distinct IDs and need one set each |
| R17-F1.2 | `use-change-detection` caller skill source → same wording, republished; installed copy matches | fixed | `docs/use-skills/use-change-detection/SKILL.md` `AnalysisRequest` sentence rewritten; `just publish-skills` republished it and `~/.claude/skills/use-change-detection/SKILL.md` contains the new sentences |
| R17-F1.3 | `bind_test_input_facts` comment in `lib/src/impact.rs` → equal IDs, not "same Git tree" | fixed | inline comment now says both sides report one ID when they capture the same commit; the docstring says a set applies to every side whose `inventory_id` equals the set's ID. Code unchanged |
| R17-F1.4 | `SideTestInputFacts` (and sibling `TestInputFacts`) public docs in `lib/src/lib.rs` → equal IDs, not "the two captures are identical" | fixed | `SideTestInputFacts` doc rewritten with the same wording. `TestInputFacts` ("bound to the captured sides whose `inventory_id` it names") and `AnalysisRequest::test_input_facts` ("for one or both sides") were already accurate: clean |
| R17-F1.5 | Sweep of other guidance sites (README, `docs/`, repo skill, code comments) that describe when one fact set covers both sides | clean | grep for `inventory`, `identical`, `same content`, `same tree`, `both sides`, and `share` with test-input context across `README.md`, `docs/*.md`, `.claude/skills/change-detection`, `lib/src`, `cli/src`: `docs/report.md` side-identity definition ("changes whenever anything captured on that side changes") is accurate and the review cites it as correct; the `cli.md`/`render.rs` "both sides" hits are rendered limit output; `documentation/tests.rs:380` concerns frontmatter reuse by content digest, which the spec prescribes, not fact binding. No other site describes when a set covers both sides |
| R17-F1.6 | Public test pinning distinct IDs for two commits with one tree (empty child commit) and one-set-per-ID clearing the limit | fixed | new `analyze::analyze_test_input_facts_match_inventory_ids_not_equal_content`: base commit and empty child (tree equality asserted), plus clean `Staged` and `Worktree` versus `HEAD`; each has zero changed files and distinct IDs; base-only set → exactly `(TestInputFactsMissing, New)`; one set per ID → no test-input limit. Passes (0.19 s); the branch-and-tag control `analyze_test_input_facts_bind_both_sides_of_one_commit` still passes |

### Progress
- starting the work on 'R17-F1 — Test-input guidance conflates identical file content with matching inventory IDs' at 19:10:49
        - defect class: guidance describes when a supplied fact set covers both sides in terms of captured content, while the binder keys on the side identity, which also digests the commit (or index head and index) that was captured
        - identity check in `lib/src/capture/identity.rs`: `commit_side` digests commit and tree, `index_side` digests head and entries, `worktree_side` digests head, index digest and entries, and each has a distinct `kind`. Equal IDs therefore arise only when both sides of a commit comparison resolve to one commit
        - repaired by the orchestrator directly; the repair is four wording edits and one test, so a subagent was not warranted (same practice as R16-F2)
        - edited `docs/overview.md`, caller skill source (republished), `lib/src/impact.rs` docstring and inline comment, `lib/src/lib.rs` `SideTestInputFacts` doc; no behavior change, so `ANALYZER_VERSION` stays 7
        - added the public test `analyze_test_input_facts_match_inventory_ids_not_equal_content`, which runs the review's empty-child-commit case together with the clean staged and worktree cases
        - no performance measurement applies, because no code path changed
- work completed for 'R17-F1 — Test-input guidance conflates identical file content with matching inventory IDs' at 19:16:48

### Completion Report

- Outcome **complete**. Elapsed duration 7 min (19:10:21 → 19:17).
- Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R17-F1).
- Instance rows: 6 total = 5 fixed (R17-F1.1, .2, .3, .4, .6) + 1 clean (R17-F1.5). No finding or instance ID remains open.
- R17-F1: the overview, caller skill, binder comments, and `SideTestInputFacts` docs now say a set applies to every side whose reported `inventory_id` equals its ID. They give a branch and a tag on one commit as the shared case, and an empty child commit or a clean index or worktree versus `HEAD` as cases with distinct IDs. A new public test pins those cases.
- No author decisions need human review.
- Changed files
        - R17-F1 docs: `change-detection/docs/overview.md`, `change-detection/docs/use-skills/use-change-detection/SKILL.md` (republished)
        - R17-F1 comments: `change-detection/lib/src/impact.rs`, `change-detection/lib/src/lib.rs` (comment-only)
        - R17-F1 tests: `change-detection/lib/tests/l1/analyze.rs`
        - Iteration records: `log.md`, `review-17.md` (frontmatter only)
- Final verification on macOS, run with no subagent active
        - `just test` in `change-detection/` passed 846 of 846 L1 tests (845 before this cycle) in 24.551 s of nextest time, with 0 skipped and none at or above 5 s. This verifies R17-F1.6 and the unchanged behavior behind R17-F1.1–.4.
        - `just lint` passed for both crates (exit 0). `just check-tier-coverage change-detection` (repo root) reported 0 stranded tests.
- No Windows cross-check was run. The change is documentation plus one test using Git plumbing already exercised cross-OS by sibling fixtures.
- No performance measurement was deferred.

## Implementation of Review Findings #18

> **started at:** 2026-11-29T19:22:33-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-18.md'
- this is iteration 18 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- the review-15 to review-17 repairs are uncommitted in this worktree; this run builds on them

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R18-F1 | The published index identity formula omits the intent-to-add marker | fixed (implementation claim) | the report reference and public fixture agree for intent-to-add and ordinary staging. The fixture reconstructs the worktree identity of a fully materialized checkout. See the dated correction below for the sparse checkout case |
| R18-F1.1 | `docs/report.md` "Identity generation 1" index row → documents the fourth `"intent_to_add"` element and when it appears | fixed | the row now gives `[path,mode,oid,"intent_to_add"]` for `git add -N` entries, stage-zero scope, and byte order. A follow-up paragraph defines `head` (or `null` when unborn), `path`, `mode`, and `oid`, says why the marker exists, and gives the review's `draft.md` example as hashed JSON |
| R18-F1.2 | Worktree side row → shares the corrected index digest; its row inputs must also be reproducible | fixed for the materialized fixture | the digest includes unchanged paths from the full inventory, such as the materialized `keep.txt` with `{"staged":false,"unstaged":false,"untracked":false}`. The reference documents the row set, the ordinary `entry` form, and the `staging` form. It still omits the indexed entry used for an absent path in a sparse checkout |
| R18-F1.3 | Sibling rows in the same table (`options_digest`, `test_input_facts.digest`, commit, empty, `comparison_id`, path interpretation, repository `id`) → each gives inputs a caller can reproduce | fixed (options and facts), clean (others) | `options_digest` said only "the serialized analysis options". It now gives the exact JSON `{"generation":1,"limits":{"file_bytes":8388608,"frontmatter_bytes":1048576,"relationships_per_origin":10000}}`, checked against `identity::options_digest` and the `side.rs` constants. The facts row now names the serialized `TestInputFacts` value. The commit row is already pinned by `capture_exact_committed_fixture_has_host_independent_identities`. Empty, `comparison_id`, path interpretation, and repository `id` were compared line by line with `identity.rs` and match |
| R18-F1.4 | Installed caller skill (`use-change-detection/report.md`, whole-file `::file`) → carries the corrected formula | fixed | `just publish-skills` in `change-detection/` published it; `~/.claude/skills/use-change-detection/report.md` contains both `"intent_to_add"]` lines and the exact `options_digest` JSON |
| R18-F1.5 | Code comments describing the formula (`lib/src/capture/identity.rs`) | clean | the `index_side` docstring already names the fourth element and the reason for it. `worktree_side` says "every inventory path", and `capture.rs:510-519` defines that set as the union of `HEAD`, the index, and the untracked leaves, which the docs now spell out. No code changed, so `ANALYZER_VERSION` stays 7 and no identity changed |
| R18-F1.6 | Public regression test that rebuilds the documented formulas | fixed | new `capture::capture_local_side_identities_follow_the_published_formula_for_intent_to_add`. After `git add -N` on an empty `draft.md` beside a committed `keep.txt`, the staged ID equals the four-element formula and differs from the three-value one. The worktree ID equals the documented worktree formula, including the unchanged `keep.txt` row. `options_digest` and `comparison_id` equal their documented formulas. After `git add draft.md`, the staged ID equals the three-value formula. Passes in 0.223 s |

### Progress

- starting the work on 'R18-F1 — The published index identity formula omits the intent-to-add marker' at 19:22:44
        - defect class: a published identity formula leaves out an input the runtime digests, so a caller cannot rebuild the reported ID from the documented inputs
        - repaired by the orchestrator directly, as in R16-F2 and R17-F1. The repair is reference text plus one test, so a subagent was not warranted
        - while writing the test, a wrong empty-blob constant and wrong row order each caused a mismatch (entries are byte-sorted). Both were fixed in the test; temporary debug prints in `identity.rs` were removed and `git diff` confirms the file is unchanged
        - the worktree reconstruction exposed the second omission (R18-F1.2): unchanged tracked paths are part of the digest
        - swept every row of the identity table against `capture/identity.rs` (R18-F1.3). `options_digest` was also not reproducible; it now gives its exact JSON
        - republished the caller skill (R18-F1.4)
        - no performance measurement applies, because no code path changed
- work completed for 'R18-F1 — The published index identity formula omits the intent-to-add marker' at 19:49:45

### Completion Report

- Outcome **complete**. Elapsed duration 28 min (19:22:33 → 19:50).
- Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R18-F1).
- Instance rows: 6 total = 4 fixed (R18-F1.1, .2, .4, .6) + 1 fixed/clean (R18-F1.3: options and facts rows fixed, the other rows clean) + 1 clean (R18-F1.5). No finding or instance ID remains open.
- R18-F1: the report reference's identity table now documents the intent-to-add marker, the full worktree row set, and the exact options JSON. A public test rebuilds the index, worktree, options, and comparison identities from the published text.
- No author decisions need human review.
- Changed files
        - R18-F1 docs: `change-detection/docs/report.md` (caller skill republished from it; the skill source file is a whole-file include and is unchanged)
        - R18-F1 tests: `change-detection/lib/tests/l1/capture.rs`
        - Iteration records: `log.md`, `review-18.md` (frontmatter only)
- Final verification on macOS, run with no subagent active (load average 11.6)
        - `just test` in `change-detection/` passed 847 of 847 L1 tests (846 before this cycle) in 24.938 s of nextest time, with 0 skipped and none at or above 5 s. This verifies R18-F1.6.
        - `just lint` passed for both crates (exit 0). `just check-tier-coverage change-detection` (repo root) reported 0 stranded tests.
- No Windows cross-check was run. The change is documentation plus one test using Git plumbing (`add -N`, `hash-object`) that sibling fixtures already exercise across OSes.
- No performance measurement was deferred.

### Record correction, 2026-11-29 (review 19)

The ledger said the published formulas let a caller rebuild every local
side identity. Its reconstruction test covers materialized paths. In
review 19 I ran `change repo --json` before and after excluding
`out/keep.txt` with `git sparse-checkout set --cone --sparse-index src`.
The file disappeared from disk and the worktree inventory ID stayed the
same. Reconstructing the row with the indexed blob matched the report's
ID. Reconstructing it with a null entry gave a different hash. The record
above now scopes the verified claim to the materialized fixture.
[Review 19 verification](review-19.md#previous-finding-verification)

## Implementation of Review Findings #19

> **started at:** 2026-11-29T20:02:14-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/review-19.md'
- this is iteration 19 of the review-to-implement cycle
- the review's `implemented` flag was already `false` before repairs began
- this run builds on the review-15 to review-18 repairs, which were uncommitted when it started. A process outside this session committed them at 20:09 (`a0169c233`), along with this cycle's first capture fix

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R19-F1 | Worktree capture ignores files recreated in sparse checkouts | fixed | every child row below is verified. The single defect site (`capture/worktree.rs` routing every skip-worktree entry to `FromIndex`) now observes the disk first. The repair covers the ledger cases. Review 20 found defects in the companion untracked scan |
| R19-F1.1 | Sniff index projection and worktree capture: a recreated skipped path (sparse full index, collapsed sparse directory, manual `--skip-worktree`) is observed on disk | fixed | `capture_sparse_checkout_reads_recreated_excluded_files_like_a_full_checkout` covers both sparse layouts (`--no-sparse-index` leaves one skipped entry per file; `--sparse-index` leaves a collapsed `out/` entry). `capture_skip_worktree_entries_are_observed_on_disk` covers the flag set by `git update-index --skip-worktree`. Both fail on the pre-fix code |
| R19-F1.2 | Worktree file rows and staging: same path, entry, and staging flags as the full checkout | fixed | the full-checkout control row for `out/settings.toml` is `modified` with `staged:false, unstaged:true, untracked:false`. Each sparse layout matches the full report byte for byte, apart from the per-fixture repository `id` |
| R19-F1.3 | Modes, symlinks, submodule pointers of a present skipped entry go through the usual observation routes | fixed | `capture_skip_worktree_entries_are_observed_on_disk`: chmod 755 on a skipped `run.sh` gives `mode_changed` and an executable entry. A retargeted skipped link gives the new link entry without following it. A skipped gitlink keeps its indexed pointer while its directory is absent and reports the commit of an initialized checkout. The mode and link cases run on Unix only, like the sibling live-link tests |
| R19-F1.4 | Generic TOML/JSON/YAML key change reported | fixed | the control asserts `["timeout"]` changes for `out/settings.json`, `.toml`, and `.yaml`. The sparse reports are equal |
| R19-F1.5 | Cargo manifest and lockfile changes reported | fixed | the control has both a `Manifest` change (added `itoa`) and a `Lock` change (`itoa` 1.0.0 → 1.0.1 in `out/Cargo.lock`). The sparse reports are equal |
| R19-F1.6 | Rust declaration and test change reported | fixed | the control has the `probe` declaration and `test_changes == ["probe"]`. The sparse reports are equal |
| R19-F1.7 | Cargo reverse relationship and declared test-input candidate preserved | fixed | the control has a `cargo_declared` relationship and a `candidate` from `out/src/lib.rs`, the source input that `in` declares. The sparse reports are equal |
| R19-F1.8 | Documentation changed-path filter matches the unchanged guide on both sides | fixed | the control has `documentation_declared` (old and new) from `out/settings.toml` to the unchanged `in/guide.md`. The sparse reports are equal |
| R19-F1.9 | Documentation header reader uses the recreated guide's new declaration on the new side | fixed | the control has an old-side-only match from `root.txt` to `out/guide.md`. The recreated guide names the unchanged `another.txt`, so there is no new-side match. The sparse reports are equal |
| R19-F1.10 | Worktree inventory ID and comparison ID change with the recreated bytes | fixed | the edited worktree ID differs from the clean one. The sparse reports carry the same worktree and comparison IDs as the full report. The absent-state IDs equal the clean full checkout's |
| R19-F1.11 | Supplied test-input facts keyed to the pre-edit worktree ID rejected as stale | fixed | in the full checkout, facts keyed to the pre-edit worktree ID give `test_input_facts_stale` and no `test_input` relationship, and facts with the fresh ID give a `test_input` relationship. Both sparse layouts reproduce both reports |
| R19-F1.12 | Sparse absent control stays clean with the indexed fallback | fixed (control kept) | each sparse layout's absent state is completed with no rows and the clean full checkout's IDs. `capture_sparse_index_matches_the_full_index_and_invents_no_deletions` still passes |
| R19-F1.13 | `--staged` and committed modes unchanged | clean | after the edits, `--staged` and `commits HEAD HEAD` are completed and empty in both sparse layouts. Neither mode calls `worktree::capture` (`capture.rs:445`) |
| R19-F1.14 | Unreadable present skipped path → `capture_failed`, partial, exit 1 | fixed | mode `000` on a present skipped `notes.txt` gives `partial` with one `capture_failed` on `notes.txt`, side `new` (Unix; the assertion is skipped when the process can still open the file). Without the fix the report was completed |
| R19-F1.S1 | Sweep: case-folded inventory names that include skip-worktree entries (`core.ignorecase`) | fixed | new `capture_case_folded_names_are_ambiguous_unless_skipped_and_absent`. Skipped `Dup.txt` and `dup.txt` with nothing on disk are completed with no rows. A present `dup.txt` gives `path_ambiguous` for both names when the filesystem folds, and only for `dup.txt` when it does not. The unflagged control gives `path_ambiguous` for both. Fails on the pre-fix code. `path_ambiguous` now has reference prose |
| R19-F1.S2 | Sweep: skip-worktree name this host cannot create | clean | such a path cannot be on disk, so `FromIndex` is verified absence. Documented in `docs/report.md` |
| R19-F1.S3 | Sweep: untracked file under an excluded sparse directory (Sniff `GitRepo::untracked_leaves`) | fixed | **A defect the review missed, found by the Linux cross-check.** gix-dir's case-sensitive index lookup (`core.ignorecase=false`, the Linux default) classifies a directory whose entries are all skip-worktree, or a single sparse-directory entry, as `TrackedExcluded` and never reads it, so an untracked `out/new.txt` disappeared from the report. On macOS the case-insensitive lookup hid this. The macOS CLI repro with `core.ignorecase=false --sparse-index` dropped the file. Fixed in Sniff, the shared owner: when any entry is skip-worktree, the walk uses an in-memory index copy without skip-worktree and sparse-directory entries, and the existing pinned-index filter keeps exact-spelling recreated tracked leaves out. The walk loses some index information, as recorded in review 20. New Sniff test `comparison_untracked_leaves_reach_directories_outside_a_sparse_checkout`, and the change-detection fixture now forces `core.ignorecase=false` so every host exercises the lookup. Both fail without the Sniff fix and pass with it. After the fix, all four CLI repro combinations (`ignorecase` true/false × sparse index on/off) report `out/new.txt` |
| R19-F1.S4 | Sweep: uninitialized gitlink and `Kept::Nothing` rereads | clean | the pointer read observes the disk before using the indexed pointer. R12-F1 verified the reread path. The separate untracked directory traversal is covered in review 20 |
| R18-F1 | The worktree identity formula omits the sparse checkout fallback | fixed | R18-F1.2 is finished. No other part of R18-F1 was open |
| R18-F1.2 | Report reference documents the indexed fallback for absent skipped paths and sparse-directory leaf expansion; null only for other absent entries; caller skill republished | fixed | `docs/report.md` documents skip-worktree observation with an example. An absent skip-worktree path contributes its indexed entry, with computed staging, instead of `null`, and each file under a sparse directory entry has its own row. The sparse fixture now rebuilds the staged and worktree IDs from the published formulas and shows that `null` gives a different hash. The caller skill is republished |

### Progress

- starting the work on 'R19-F1 — Worktree capture ignores files recreated in sparse checkouts' at 20:03:10
        - defect class: a capture path substitutes Git-side content for a tracked path before observing whether that path is present on disk
        - repaired by the orchestrator directly, without a subagent: the fix is one branch in one function, and the review had already traced every consumer to that branch
        - sweep of sites that put Git content in place of disk content on the worktree side
                - `capture/worktree.rs` `capture()`: every `skip_worktree` entry went straight to `DiskResult::FromIndex` (the defect). Now every entry is observed, and `FromIndex` is returned only for verified absence: nothing at the path, a missing parent, a non-directory parent, or a directory where a non-gitlink is expected
                - `host_components()` returning `None` for a skip-worktree entry: this host cannot create the name, so the path is necessarily absent. It keeps `FromIndex` (clean by invariant). A non-skipped entry still gets `path_not_materializable`
                - case folding (`core.ignorecase`): skipped entries used to be excluded from the folding count, so a present file could be claimed by either name. Now they are counted. A non-skipped ambiguous entry fails as before. A skipped one fails with `path_ambiguous` only when something is present, and keeps `FromIndex` when nothing is. No test covered `path_ambiguous` before; one does now
                - uninitialized gitlink directory → indexed pointer (`capture.rs` `GitlinkDir`/`Ok(None)`): this describes what Git checked out, and the disk was observed. Clean
                - `Kept::Nothing` → `Source::Object` for bytes equal to a known blob: this was verified in review 12 (R12-F1); bytes are reread only when the blob ID matches. Clean
                - untracked files under an excluded sparse directory: checked with the CLI in both index layouts. `out/new.txt` was reported `added` and `out/b.txt` `modified`, matching `git status`. Clean, and now pinned by the consumer fixture (`out/untracked.txt`)
                - `--staged` and `--base/--head` never call `worktree::capture`. Clean, and asserted in the fixture
        - comments updated: the `DiskResult::FromIndex` doc, the new `Item` fields, the inline comment at the absence branch, and the digest comment in `capture.rs` ("Indexed leaves standing in for absent skip-worktree paths need digests")
        - a concurrent process outside this session committed the worktree at 20:09 as `a0169c233` (with the in-progress capture fix and first test draft) and `09f92ccc5`. This session made no commits. The later test and documentation edits are uncommitted
        - regression proof: with `capture/worktree.rs` temporarily restored to `8ccadda6a` (before the fix), the three new capture tests fail and the existing sparse test passes. With the fix, all four pass
        - `ANALYZER_VERSION` stays 7: `8ccadda6a` reports 6, and the 6 → 7 bump is in `a0169c233` together with this fix, so no released analyzer 7 behaves differently
- work completed for 'R19-F1 — Worktree capture ignores files recreated in sparse checkouts' at 20:23:40
- starting the work on 'R18-F1 — The worktree identity formula omits the sparse checkout fallback' at 20:20:30
        - defect class: a published identity formula leaves out an input the runtime digests (same class as R16-F2, R17-F1, and R18-F1)
        - `docs/report.md`: added a skip-worktree paragraph and example under "Comparison and identities". The worktree-row paragraph now says an absent skip-worktree path contributes its indexed entry with computed staging, not `null`, and that each file under a sparse directory entry gets its own row. The paths section covers skip-worktree names this host cannot create and documents `path_ambiguous`, which had no prose before
        - test: the existing `capture_sparse_index_matches_the_full_index_and_invents_no_deletions` now rebuilds the sparse staged ID from the index formula. It rebuilds the sparse worktree ID with the indexed `out/b.txt` entry, and a `null` entry gives a different hash
        - `just publish-skills` republished `use-change-detection`; the installed `report.md` contains the new skip-worktree and `path_ambiguous` text
- work completed for 'R18-F1 — The worktree identity formula omits the sparse checkout fallback' at 20:25:10
- starting the work on 'R19-F1.S3 — Sniff untracked walk skips excluded sparse directories' at 20:38:00
        - found by the first Linux cross-check: the sparse/full equality failed because the sparse report lacked the untracked `out/untracked.txt`
        - root cause in gix-dir 0.32 `resolve_file_type_with_index`: in case-sensitive mode a directory whose entries are all skip-worktree, or a single sparse-directory entry, gets `Property::TrackedExcluded` and is pruned unread. No walk option overrides this
        - fix in `sniff/lib/src/filesystem/git/comparison.rs` `untracked_leaves`: when any pinned entry is skip-worktree, walk an in-memory copy of the index with those entries and sparse-directory entries removed. A repository without skip-worktree entries walks the shared persisted index, so the common path is unchanged
        - docs: `untracked_leaves` contract comment, `sniff/docs/sniff-library-architecture.md` (with an example), repo skill `.claude/skills/sniff/remote-and-repository.md`. Sniff has no caller skill
- work completed for 'R19-F1.S3 — Sniff untracked walk skips excluded sparse directories' at 20:52:00
- starting the work on 'Windows slow tests (cross-check)' at 21:40:00
        - the first Windows cross-check in this cycle passed its assertions and had five change-detection tests at or above 5 s, so its timing gate was red. The first rerun after the Sniff change had 15 over-budget cases. Reviews 3 and 4 also ran Windows cross-checks and recorded no over-budget cases
        - attempt 1: `rename_routing::rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side` (18.3 s and 27.5 s on Windows) looped over a 5 × 3 matrix of Git fixtures in one test. It is now five `macro_rules!` tests, one per file kind, plus the guard `rename_to_disabled_every_case_has_a_test` that ties the case table to the macro list. Each case takes about 0.7 s on macOS. None was slow in the next Windows run
        - attempt 2: in that run, this cycle's consumer test took 5.86 s on Windows. It is split into `capture_full_checkout_control_reaches_every_sparse_consumer`, `capture_sparse_entries_read_recreated_excluded_files_like_a_full_checkout`, and `capture_sparse_directory_reads_recreated_excluded_files_like_a_full_checkout`. Each runs one layout
        - final measured run after both fixture splits: all 808 Windows tests passed their assertions. The timing gate remained red with ten at or above 5 s, all predating this cycle: `document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher` 8.2 s, `document_header_copied_guides_are_parsed_once_and_scanned_to_the_fence` 7.9 s, `cargo_identity_inherited_bad_definition_agrees_across_definition_consumer_and_membership` 7.2 s, `document_header_fenced_markdown_module_declines_its_rust_placement_in_every_mode` 6.9 s, `root_interpretation_native_backslash_after_large_body_binds_platform_outcome` 5.8 s, `reexport_direct_and_enclosing_gates_affect_only_their_leaves` 5.7 s, `document_header_large_rename_to_yaml` 5.5 s, `document_header_pinned_module_size_controls_in_every_mode` 5.4 s, `document_header_large_rename_to_text` 5.4 s, and `document_header_large_rename_to_toml` 5.3 s. The corresponding macOS and Linux suite runs stayed within 5 s. The Windows timings vary by run, and review 20 records both the package and isolated times
        - per the cross-OS rule (three attempts), `os_failing: windows` is set on the spec. macOS and Linux are green. Next action, on the Windows host: split these matrix-style tests, or reduce their Git spawns, until each is under 5 s
- work completed for 'Windows slow tests (cross-check)' at 22:01:00

### Completion Report

- Outcome **complete** for the review findings. Elapsed duration 2 h (20:02 → 22:03). Windows has 10 pre-existing tests over the 5 s bar after three attempts, so the spec carries `os_failing: windows` as the cross-OS rule directs; macOS, the required host, is fully green.
- Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed (R19-F1, R18-F1).
- Instance rows: 19 total. R19-F1.1–.12 and .14 fixed (13). R19-F1.13 clean. Sweep rows: R19-F1.S1 fixed, R19-F1.S3 fixed (a Sniff defect the review missed), R19-F1.S2 and .S4 clean. R18-F1.2 fixed. No finding or instance ID remains open.
- R19-F1: worktree capture observes every skip-worktree entry on disk and keeps the indexed entry only for verified absence. The recreated-file fixtures in both sparse index layouts, and the exact-spelling file with a hand-set flag, now pass their full-checkout comparisons. Unreadable present files fail with a scoped `capture_failed`. Case-folded names that include skipped entries are ambiguous unless nothing is on disk. Sniff's untracked walk now reads directories outside a sparse checkout.
- R18-F1: the identity reference documents the indexed fallback and the leaf expansion of sparse directories, and a test rebuilds the sparse IDs from the published text. The caller skill is republished.
- No author decisions need human review. Decisions recorded in this log: skip-worktree entries take part in case folding, and Sniff walks an index copy without skip-worktree entries, which reaches the excluded directories. Review 20 found additional path, ignore, and submodule decisions that need the removed entries.
- Changed files
        - R19-F1 code: `change-detection/lib/src/capture/worktree.rs` and the comment in `change-detection/lib/src/capture.rs` (both committed in `a0169c233` by a process outside this session); `sniff/lib/src/filesystem/git/comparison.rs` (R19-F1.S3)
        - R19-F1 tests: `change-detection/lib/tests/l1/capture.rs`, `sniff/lib/tests/l1/comparison.rs`
        - R18-F1 and R19-F1 docs: `change-detection/docs/report.md` (caller skill republished), `sniff/docs/sniff-library-architecture.md`, `.claude/skills/sniff/remote-and-repository.md`
        - Windows slow-test repair: `change-detection/lib/tests/l1/rename_routing.rs`
        - Iteration records: `log.md`, `review-19.md` and `spec.md` (frontmatter only)
- Final verification
        - macOS `just test` in `change-detection/`: 857 of 857 passed, none at or above 5 s (24.996 s nextest time, load average 5.2). This verifies R19-F1, R18-F1.2, and the test splits
        - macOS `just test` in `sniff/`: 3,665 passed, 35 skipped, none at or above 5 s. This verifies R19-F1.S3
        - `just lint` passed in both areas. `just check-tier-coverage` reported 0 stranded tests for `change-detection` and `sniff`
        - Regression proof: with the pre-fix `worktree.rs`, the three new capture tests failed. With the pre-fix Sniff walk, the Sniff test and the change-detection sparse/full test failed
        - `just cross-check --os linux`: change-detection 804 passed and Sniff 2,663 passed, none slow (run before the test splits; the splits change no Linux-specific code)
        - `just cross-check --os windows`: Sniff 2,570 passed, none slow. All 808 Change Detection tests passed their assertions. The timing gate was red because ten tests exceeded 5 s (see above)
- Performance: review 19 measured `change repo --base/--head`, which never reaches `capture_worktree` (`capture.rs:445`) or the untracked walk, so the measured code did not change. The worktree path changed, including the check for skipped entries in the pinned index. Review 20 repeated the prior worktree measurements.
- `ANALYZER_VERSION` stays 7; the 6 → 7 bump shipped in `a0169c233` together with this fix.

### Record correction, 2026-11-29 (review 20)

The entries above now scope the recreated-file and exact-spelling checks
to the tested fixtures. In the shipped CLI, a skipped Git path
`Notes.toml` with disk spelling `notes.toml` produced two
`path_ambiguous` diagnostics on a case-insensitive macOS volume.
The same CLI included ignored files after excluding their tracked
`.gitignore` in both sparse index layouts, and read child files under
a skipped uninitialized submodule. The submodule pointer itself was
unchanged. The corrected results and controls are in
[review 20](review-20.md#unblocked-findings).

The prior entry also misstated the Windows run history and passed
assertions as a passing test gate. The review 3 and 4 logs explicitly
record Windows runs. In the final review 19 Windows output, 808 tests
passed their assertions and ten exceeded 5 s. For example, the large
backslash fixture took 1.894 s in the saved Linux run, so the claim
that every such fixture took less than 1 s on both macOS and Linux
was too broad. Review 20 repeated the worktree timings and measured
the Windows fixtures in isolation, with the package-run readings
preserved in the review.

## Implementation of Review Findings #20

> **started at:** 2026-11-30

- this implementation repairs both findings in `review-20.md`; it is iteration 20 of the review-to-implement cycle
- the author asked for the cycle to be driven to closure, with repairs that remove machinery rather than extend it

### Finding Ledger

| ID | Finding or required instance and expected result | Disposition | Verification evidence |
| --- | --- | --- | --- |
| R20-F1 | The sparse worktree scan loses tracked paths, ignore rules, and submodule boundaries | fixed | The regressions came from the review 19 Sniff walk change (`b0b6df40f`), which removed skip-worktree and sparse-directory entries from the walk index. That change, its Sniff test, and its two doc passages are reverted to their state before `b0b6df40f`. The capture fix for recreated tracked files (`a0169c233`, in Change Detection) is kept |
| R20-F1.1 | Ignore file absent from a sparse checkout still applies | fixed | `change --json` on a cone checkout excluding `out/` with tracked `out/.gitignore` naming `hidden.toml`: reports only `out/visible.toml` |
| R20-F1.2 | Present ignore precedence, ordinary untracked leaf, nested repository | clean | unchanged by the revert (the pre-R19 walk) |
| R20-F1.3 | Uninitialized submodule contents are never read | fixed | a deinitialized submodule `sub` with `sub/leak.toml` and `--skip-worktree sub`: completed, no rows |
| R20-F1.4 | One tracked path with a different disk spelling | fixed | `Notes.toml` committed, `notes.toml` on disk, flag set: one `modified Notes.toml`, no `path_ambiguous` |
| R20-F1.5–.11 | Downstream consumers of the leaked rows | fixed | every consumer read the leaked rows from the walk; with the walk reverted none reaches the report. The sparse capture fixtures pass in both index layouts |
| R20-F1.12 | Sniff's nested-repository projection | fixed | the walk is the pre-R19 walk; Change Detection does not consume that list |
| R20-F2 | Windows Level 1 tests exceed the five-second package-run budget | fixed | see Final verification. No test was split; per-test work was reduced |

### Decisions

- **Boundary instead of machinery.** With `core.ignorecase=false` (Linux's default), gix's directory walk does not enter a directory a sparse checkout excludes, so a *new untracked* file there is not listed. Making it visible required removing index entries from the walk, which broke ignore rules, submodule boundaries, and case matching (R20-F1). The case is now documented in `docs/report.md` instead. The sparse capture fixture no longer adds `out/untracked.txt`. `ANALYZER_VERSION` 7 → 8.
- **Slow tests: less work, not more tests.** Measured on the Windows rig, one Git process costs about 40 ms idle, and an `add`/`commit`/`rev-parse` sequence about 240 ms; analysis of these fixtures took 2–20 ms per mode on macOS. The repairs remove work:
  - the workspace test profile optimizes `blake3`, `sha1dc`, and `zlib-rs`, which hash and inflate every captured blob (the 9 MiB rename fixtures went from 1.93 s to 0.86 s on macOS);
  - `Repo::commit_all` reads the new commit from the loose ref instead of running `git rev-parse`; `Repo::commit_staged` skips a repeated `git add -A`; `Repo::duplicate` copies a committed template instead of rebuilding it with Git;
  - the schema validator is compiled once per test process;
  - `copied_guides` drops its single-copy case, which the six-copy case covers; `cargo_identity_inherited_bad_definition…` commits its five pairs in one repository; the fenced-module and selected-prefix tests start each case from one committed template.
  - An `opt-level = 1` trial for `change-detection` itself changed the selected-prefix test by 4% and was not kept.

### Completion Report

- Outcome **complete**. Parent findings: 2 total = 2 fixed. No finding or instance ID remains open.
- Changed files
        - R20-F1: `sniff/lib/src/filesystem/git/comparison.rs`, `sniff/lib/tests/l1/comparison.rs`, `sniff/docs/sniff-library-architecture.md`, `.claude/skills/sniff/remote-and-repository.md` (reverted); `change-detection/lib/tests/l1/capture.rs`; `change-detection/docs/report.md`; `change-detection/lib/src/report.rs` (`ANALYZER_VERSION` 8)
        - R20-F2: `Cargo.toml` (test profile); `change-detection/lib/tests/l1/{common,document_headers,cargo_identity}.rs`
        - Docs and skills: `change-detection/docs/overview.md` (use cases, neighboring tools, what to expect), the caller skill (republished), `.claude/skills/change-detection/SKILL.md`, `sniff/docs/cli/repo_blast-radius.md`
- Final verification
        - macOS: Change Detection 857 of 857 passed (18.1 s); Sniff and Change Detection together 3,196 run, all passing after the fixture update. `just lint` clean in both areas
        - `just cross-check change-detection --os windows`: 808 of 808 passed, **0 at or above 5 s**, slowest 3.93 s; package run 70.3 s (review 20: 104.9 s, ten over 5 s). Summed test time 701 s (from 840 s)
        - `just cross-check change-detection --os linux`: 811 of 811 passed, none slow (slowest 0.38 s)
