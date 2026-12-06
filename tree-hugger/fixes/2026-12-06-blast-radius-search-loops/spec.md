---
kind: fix
created: 2026-12-06
status: draft-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
next-spec: 2026-12-04-runnable-test-dependents
related:
    - 2026-12-04-blast-radius
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Blast radius: search each file once, not once per changed symbol

## Why this exists

`hug blast-radius` with dependents is too slow to run at the start of every
implementation phase, which is what `2026-12-04-blast-radius` needs. On a
large change, most of a warm run is spent in two loops whose cost is the
number of files multiplied by the number of changed symbols. Neither loop is
reference resolution, and neither needs a stored reference graph to fix.

This spec removes the two multiplications. The report does not change.

## What was measured

Measured on 2026-12-06 against base `ae1fd0fea` (the last commit before the
final phase of `2026-11-30-log-entries`), compared with the working tree:
1,459 changed files, 799 of them Rust. The machine had a load average of 10
to 17 throughout, so the absolute times are pessimistic; the proportions are
what matter.

Warm runs with `--depth 2`, every file's analysis already cached:

| Package | Changed declarations | Files searched | Warm time |
|---|---|---|---|
| `darkmatter/lib` | 1,741 | 1,133 | 83 s |
| `claudine/cli` | 1,545 | 761 | 20 s |
| `claudine/lib` | 566 | 820 | 14 s |
| `darkmatter/dmls` | 676 | 236 | 7 s |
| `darkmatter/cli` | 763 | 236 | 4 s |
| `simplified-schema/lib` | 103 | 194 | 3 s |
| `renderable` | 4 | 85 | 0.3 s |
| **Sum** | 5,398 | 3,465 | **about 133 s** |

The same seven packages take about 11 s with `--count`, which skips the
dependent search. So about 120 s is the search.

Where the 83 s in `darkmatter/lib` goes, from sampling the main thread every
0.4 s (212 samples; `perf` is not installed on the host):

| Stage | Share | Time |
|---|---|---|
| Setup: Git diff, declaration diff, package inventory, resolver facts | 7% | 6 s |
| Candidate selection, level 1 | 4% | 3.6 s |
| Candidate selection, level 2 | 21% | 18 s |
| Search, level 1 | 23% | 19 s |
| Search, level 2 | 42% | 35 s |
| Decoding candidates, ordering, output | 2% | 2 s |

Within the 54 s of search, about 31 s is rescanning files once per changed
symbol, about 19 s is resolver lookups (mostly
`rust::members::written_form`), and about 4 s is re-parsing candidate files
on one thread. `claudine/cli` has the same shape: selection 43%, rescanning
30%.

At this change size the name indexes prune almost nothing: 1,044 of the
1,133 files in `darkmatter/lib` were level 1 candidates.

## The two loops

### Candidate selection asks one question per file and name

`lookup` in `tree-hugger/lib/src/cache/store/reader.rs` decides which files
can mention a changed name. For each file it runs one
`SELECT EXISTS (… WHERE analysis_key = ?1 AND name = ?2)` per name, on the
single reader connection. With 1,133 files and a few thousand names that is
millions of statements; the fitted cost is about 6 µs each.

The caller then repeats the multiplication in memory: `mentions` in
`tree-hugger/lib/src/package/references/search.rs` checks every seed's names
against a file's matched names by scanning a `Vec`.

### The search walks each file once per changed symbol

`search_level` in the same file loops over the candidate files, and for each
file calls `collect_sites` once per seed. Every call walks the file's whole
import list, its module-bound locals, its impl clauses, and its whole
occurrence list (twice), computing a name key for each entry, to find the
few entries that carry that one seed's name. With 1,044 files and 1,741
seeds, a file's occurrences are walked millions of times in total.

The file loop itself runs on one thread.

## What changes

1. **Candidate selection is one set-based query per level.** The names of a
   level are matched against the name index in one pass (a temporary table
   joined to the index, or `name IN (…)` in batches), returning for each
   file the names it holds. The trust checks per file (generation and
   projection marker) stay as they are. A file whose index cannot be trusted
   is still `Unknown` and still analyzed.
2. **Name matching in memory uses a set.** `search_level` builds, once per
   level and language family, the set of name keys the seeds can be written
   as, and tests a file's names against it.
3. **Each candidate file is walked once per level.** Before any seed is
   considered, the file's imports, module-bound locals, impl clauses, and
   occurrences are keyed by name once. Each seed then reads only the entries
   under its own name and aliases. A seed whose names the file does not hold
   costs one lookup, not a walk.
4. **Measure, then decide on threads.** With 1 to 3 in place, measure again.
   If the per-file search is still the largest stage, run candidate files in
   parallel, as the analysis step before it already does. This item is
   skipped if it does not pay or if `Side` cannot be shared across threads
   without restructuring.

Nothing here changes which sites are found, their tier, their route, or
their order.

## What must not change

- The JSON, JSON Lines, and listing output is byte-identical before and
  after, for every existing fixture and for the large change above.
- The order in which candidates are judged before any lookup settles (a
  candidate parsed with recovery limits what the others prove) is kept.
- Files with no trusted index are still analyzed in full.
- The resolver, the cache schema, and `EXTRACTOR_REVISION` are untouched, so
  no cached analysis is invalidated.

## Acceptance

- **Same output.** A test compares the full report from the old and new
  paths on the existing blast-radius fixtures. Before the old path is
  deleted, the report for the large change (base `ae1fd0fea`, each of the
  seven packages, `--depth 2 --json`) is captured and compared with the new
  one.
- **Work is counted, not timed, in tests.** A test with many seeds and many
  files asserts through `WorkCounters` that index statements per level do
  not grow with the number of names, and that occurrence visits per file do
  not grow with the number of seeds. No test asserts a wall time.
- **Time is reported.** The implementation log gives warm times for the
  seven packages before and after, measured on a quiet machine with at least
  three runs each, and a stage breakdown for `darkmatter/lib`.
- **Target.** The warm sum for the seven packages at `--depth 2` falls from
  about 133 s to 55 s or less. This figure is an estimate from the stage
  shares, not a measurement; if the implementation reaches the structural
  goals above and misses it, the log says where the remaining time is.

## Tests

- Seeds that share a name, a seed with aliases, and an import alias of a
  seed in the same file each still produce their own sites.
- A JavaScript file that binds a module member through `require` still
  reaches the seed (the `MODULE_LOADER` path).
- A file with an untrusted index and a file with a trusted index that holds
  none of the names are still treated differently.
- A level with no seeds and a package with no candidate files still return
  an empty result without querying.

## Documentation

- `tree-hugger/docs/blast-radius.md` and `tree-hugger/docs/cache-design.md`:
  correct any description of candidate selection that the change makes
  wrong, and state the measured cost of a large change.
- The `tree-hugger` repo skill, if it describes the search loop.

## Non-goals

- References from other packages. Rust lookups into another crate return
  "outside" today; that is separate work.
- Storing resolved references. Whether that is needed is decided after this
  lands, from the new timings.
- The resolver lookups themselves (about 19 s of the 83 s). They are the
  next thing to measure once the loops are gone.
- Any change to what the report contains.

## Rulings

Decided by the author on 2026-12-06.

1. **This fix lands before `2026-12-04-runnable-test-dependents` is
   implemented.** Both change `search_level` and `collect_sites`, and that
   feature adds a walk from dependents back to tests, which adds levels and
   so multiplies the cost this fix removes. Its test walk is built on a
   search that visits each file once. That spec carries the `depends-on`.

    Rejected: the feature first (the new walk is written against loops that
    are then restructured), and both as one change (a behavior change and a
    no-behavior-change refactor share a diff, which makes "the output is
    identical" harder to prove).
