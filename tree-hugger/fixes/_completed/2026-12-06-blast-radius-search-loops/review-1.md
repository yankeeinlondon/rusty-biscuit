---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-16T16:10:10-08:00
spec: 2026-12-06-blast-radius-search-loops/spec.md
implemented: false
description: "A **fix** review of `2026-12-06-blast-radius-search-loops/spec.md`"
fix: 2026-12-06-blast-radius-search-loops/review-1.md
---

# Review 1: Blast radius search loops

The fix is production ready. No findings or decisions requiring the author
were identified. This is the first implementation review, so there are no
previous findings to reconcile.

The review compared the implementation with the specification and plan,
read the eight changed Rust files against predecessor `d3cca328d`, checked
the updated documentation and skills, and verified the saved comparison
outputs. Two agents independently reviewed the implementation decisions
and the specification in parallel before the code review.

## Findings

None.

## Implementation decisions (informational)

These choices stay within the specification and are recommended as
implemented. None warrants interrupting the author.

- **Separate indexing from matching.** The only explicit
  `decisions-for-review` entry splits the tree-hugger library's private
  [FileEvidence helper](tree-hugger/lib/src/package/references/search.rs:615)
  into file-only construction and seed-dependent matching. This makes the
  counters distinguish fixed indexing work from matching work. The split
  is internal and inexpensive to change.
- **Choose bounded database batches and preserve source order.** The
  combined reader request deduplicates analysis keys, checks both indexes
  in one transaction, matches batches of 128 keys and 768 names, and
  restores duplicate answers to their original positions. These mechanics
  follow the plan and meet the specification's bind-limit, trust, and
  attribution requirements.
- **Use private name maps and ordered evidence positions.** Per-language
  maps merge declared and re-export name roles. File-local groups retain
  original evidence positions, and matching sorts those positions before
  resolving sites. The four work counters accumulate evidence totals
  locally and publish them once per level. These are internal design
  choices consistent with the specified ordering and work bounds.
- **Replace the unavailable measured snapshot.** The frozen replacement
  contains 2,618 tracked differences from the base, including 1,487 Rust
  paths, plus selected untracked files. The specification expressly allows
  this substitution when the old binary captures the replacement first
  and both sides use the same input. The implementation records the base,
  source revision, path, settings, and captured index.
- **Choose focused test fixtures.** The counter comparison adds 16 and
  2,000 absent seeds to a fixed Rust fixture with two identical callers.
  The existing loader test was extended with a computed member and all
  four report modes rather than adding a duplicate test. The Phase 2
  cross-language test was reused in Phase 3. These choices preserve the
  acceptance criteria's purpose.
- **Choose work organization and verification scope.** Phase 2 was done
  directly because its changes were coupled; independent Phase 3 test work
  was delegated. The full area run covered both the library and its CLI
  consumer when a narrower dependent slice was unsuitable. Other
  operating systems remain CI's responsibility under the review rules.
- **Correct related skill drift.** Updating the removed loader-helper
  reference and adding the new counters to the API reference keeps the
  repository skill consistent with the implementation.
- **Complete staged verification in later phases.** Search-level counter
  tests deferred from Phase 2 were completed in Phase 3. Frozen-report
  comparisons deferred from Phase 3 were completed in Phase 4. There is no
  remaining deferred implementation work. Parallel search and
  cross-package search remain explicit non-goals; runnable-test discovery
  remains the separately authorized following feature.

## Requirement verification

Every changed requirement concerns search results, database behavior, or
deterministic work. Level 1 public-API and subprocess checks are appropriate;
the fix changes no terminal rendering or keyboard interaction that needs
Level 2 or Level 3 evidence.

| Requirement | Strongest relevant verification | Result |
| --- | --- | --- |
| Preserve JSON, JSON Lines, plain output, incoming references, and exit status | Old/new frozen CLI outputs; Level 1 loader parity and existing worker/cache comparisons | All 21 large-report stdout/stderr/status pairs and all 36 small-fixture pairs are byte-identical |
| Batch name matching without per-name database statements | Level 1 `a_reference_lookup_matches_both_indexes_in_bounded_batches` and `the_name_matching_statements_search_by_analysis_key` | Both batch boundaries, sorted unions, duplicate keys, unrelated keys, empty requests, and key-constrained query plans pass |
| Added absent seeds do not repeat evidence scans | Level 1 `absent_seeds_add_no_work_beyond_name_batches` | Fixed control sites and evidence counts with 0, 16, and 2,000 extra seeds; name statements grow only from 2 to 6 |
| Empty or incompatible levels perform no lookup; trusted empty results skip full analysis | Level 1 `a_level_without_compatible_seeds_does_no_lookup_work` and `a_trusted_empty_answer_skips_occurrence_analysis` | Zero lookup work for empty/incompatible levels; zero occurrence loads and evidence work after trusted pruning |
| Same-name seeds, re-export spellings, aliases, and normalized spellings preserve ownership without duplicate sites | Level 1 name-map and overlapping-reach tests; public Rust re-export and same-name depth-two fixtures | Pass; each seed position is retained and each selected evidence entry is offered once |
| Loader fallback retains renamed, dynamic, and computed members when name indexes miss the member | Level 1 `annotated_and_defaulted_required_member_aliases_in_both_reports`, plus predecessor sample | Pass in uncached, cold, and warm runs across four modes; missing member rows are explicitly asserted |
| Untrusted indexes fall back and repair; identical source bytes retain separate paths | Level 1 store damage/repair tests, CLI `a_warm_run_restores_deleted_cache_index_markers`, public cache-mode fixtures, and two-caller counter fixture | Pass; unknown answers cannot prune files and duplicate analysis keys retain both callers |
| Preserve recovery limits, removed uses, deeper dependents, and shared-position evidence precedence | Level 1 public blast-radius, damaged-alternative, relation-clause, field, and incoming-reference fixtures | Pass; inspection confirms coverage is completed before resolution and evidence retains impl/relation/ordinary/field order |
| Record a same-host warm timing pair on frozen input | Saved run manifests and implementation log | `darkmatter/lib`: 291.470 s before, 99.574 s after; timing is descriptive, not a pass threshold |
| Update cache/search documentation and repository skills | Review of both changed topic pages and four skill pages | They describe the implemented lookup, eligibility, repair, ordering, and counters |

The class sweep covered both reference-name projections, their shared
single-index reader, source-order restoration, stored and fresh candidate
eligibility, ordinary imports, module-bound locals, computed members, Rust
impl clauses, declared relations, ordinary occurrences, field occurrences,
and the source-position context check. No defect class requiring a finding
was identified. The existing resolver decisions remain unchanged.

The input robustness matrix does not apply: this change adds no file-format
or configuration loader, deserializer, or field validator. It queries the
existing cache schema and groups existing analysis evidence. Cache damage
continues through the existing trust and repair checks; neither the stored
format nor extractor revision changes.

## Review execution

Checks ran on Linux from this session's worktree:

- `just test --no-fail-fast` in `tree-hugger/`: **7,226 passed**, zero
  failures or skips. Library: 4,246; CLI: 2,980. The canonical run took
  1 minute, 17 seconds including build time.
- `just lint` in `tree-hugger/`: passed for both packages.
- `just check-tier-coverage tree-hugger`: zero stranded tests. The new
  private tests compile in the library test target; the modified CLI test
  is declared by the `changed` binary. Their names select Level 1, and the
  run log confirms they executed.
- Direct byte comparisons of the saved before/after reports and sample
  outputs: 57 matching file pairs, zero mismatches. The saved manifests
  corroborate the recorded timing pair and matching exit statuses.
- `git diff --check`: passed.

Review test and lint logs are `/tmp/blast-radius-review-1-tests.log` and
`/tmp/blast-radius-review-1-lint.log`. Large-workload evidence remains under
`target/blast-radius-search-loops-evidence/`. The expensive timing runs
were not repeated; the review verified their saved outputs and manifests.

### Reported slow tests

None. The review's full Level 1 run recorded zero tests at or above five
seconds, consistent with the implementation record.

## Implementation record correction

The Phase 1 evidence-layout table incorrectly said the stable comparison
binary was currently the predecessor. Direct file-byte comparison showed
that it equals the final binary and differs from the predecessor, matching
the Phase 4 account. The table was corrected in place and a dated
2026-12-16 verification note was appended to the implementation log. This
record correction is not a finding. The specification was not edited.
