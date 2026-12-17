---
kind: fix
created: 2026-12-06
status: finalized-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
review-iterations: 1
implemented: true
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
open-rulings: []
implemented-by: claude/opus
ready: true
human-review: false
---

# Blast radius search with one evidence index per file and level

## Why this exists

`hug blast-radius` lists changed declarations and follows references back
to the code that uses them. That search is too slow over large changes to
run at the start of every implementation phase, as the planned Claudine
blast-radius command needs (`2026-12-04-blast-radius`). This fix batches the
cache lookups that select files to search and indexes each eligible file's
evidence by name once per search level. A search level covers direct uses of
the declarations being searched at that step. At the next level, the
search looks for uses of the declarations that own the proven references
from the previous level.

The change is internal to Tree Hugger's package reference search, which
also supplies incoming references to `hug refs`. Both commands keep their
existing results.

## What was measured

Measured on 2026-12-06 against base `ae1fd0fea` (the last commit before the
final phase of `2026-11-30-log-entries`), compared with the working tree:
1,459 changed files, 799 of them Rust. The machine had a load average of 10
to 17 throughout. Use the timings to identify where time was spent on that
run.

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

The same seven packages took about 11 s with `--count`, which skips the
dependent search. Searching for dependents added about 120 s in this run.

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

Within the 54 s of search, about 31 s went to repeated file scans, about
19 s to resolving references (mostly interpreting how Rust code writes
member names), and about 4 s to parsing candidate files again on one
thread. In `claudine/cli`, candidate selection took 43% of the run and
repeated scans took 30%.

At this change size the name indexes prune almost nothing: 1,044 of the
1,133 files in `darkmatter/lib` were level 1 candidates.

## The two loops

### Candidate selection asks one question per file and name

In the `tree-hugger` library, the cache reader's
[`lookup`](tree-hugger/lib/src/cache/store/reader.rs) checks the stored
names a file uses or imports. For each trusted file index it runs one
existence query per requested name. With 1,133 files and a few thousand
names that is millions of statement executions. Their estimated cost is
about 6 µs each.

The library's [`search_level`](tree-hugger/lib/src/package/references/search.rs)
also rebuilds the overall name set by walking all declarations being
searched, called seeds, for every relevant file. It then checks each
file's returned names by walking the seeds again and scanning the list of
matches for each name.

### The search walks each file once per changed symbol

For every candidate file, the `tree-hugger` library's
[`collect_sites`](tree-hugger/lib/src/package/references/search.rs) repeats
the same walks for each compatible seed. It looks at imports, locals
bound to module members, Rust trait implementations, declared type
relations, and recorded uses of names. It walks the recorded uses twice,
once for ordinary uses and once for fields. Most entries examined on each
walk belong to other names.

## What changes

### Select candidate files

Build a map from normalized names to seed positions once per level for
each file language present. Include each seed's declared name and its
re-export names. Use the current language compatibility and name
normalization rules. For example, a TypeScript seed can match a JavaScript
file, and a Rust declaration written `r#type` can match the key `type`.
Keep every seed position under a shared key, since two declarations with
the same name can have different dependents.

Send one bulk lookup for the level's distinct analysis keys and union of
requested names. Return the matching names from both the use-name and
import-name indexes. Use the existing SQLite indexes with set-based
queries over requested keys and names. Bound any parameter batches so
large changes fit SQLite's bind limit. Match stored rows against the
request without enumerating all file/name pairs or scanning unrelated
analyses. Trust checks may still do work per distinct key. Return sorted,
distinct names in the original source order, including separate answers
for files that share an analysis key.

Check the generation, marker revision and row count for each index in the
same database snapshot as its name lookup. A known empty result requires
both trusted indexes. If either cannot answer or the cache read fails, use
the existing fallback to full analysis. Keep the repair and diagnostic
behavior and use the same eligibility rule on cached names and freshly
analyzed names.

Check each file's names against the map for its own language. For
JavaScript and TypeScript, keep the current candidate rule for `require`
and dynamic `import()`. Include `require` in the requested names for
these files and keep the source check for dynamic imports. The indexes
can miss the original member in
`const { read: parse } = require("./api")`. In a file with either loader,
retain the existing substring check for a compatible seed's declared
name or re-export spelling as written.

### Judge candidate coverage before resolving sites

Complete the candidate pass in inventory order before resolving any
sites. Use the existing name or loader check before recording parse
recovery from a candidate's full analysis. Keep the current unreadable
and recovery reports. A file parsed with recovery can hold a route or a
competing declaration, so those limits must be known before judging what
a lookup from another file proves.

### Index evidence in each eligible file

Walk imports, module-bound locals, Rust impl clauses, declared type
relations, and name occurrences a fixed number of times per eligible file
at each level. Reuse the file's name groups for all seeds and release the
groups after processing the file. Use the groups to find relevant seeds
and evidence, so the search skips seeds with no evidence in that file and
never scans an entire collection to find entries for one seed.

- Keep re-export spellings, renamed imports, and locals bound to module
  members distinct. `use a::parse as p` makes `p` eligible for seeds
  named or re-exported as `parse`, subject to the existing binding rules.
  A local for a computed module member remains
  eligible for every compatible seed, and still needs the same proof of
  where it binds. A field use still matches the seed's declared name.
- Process a seed's evidence in the current order. Authored Rust impl
  clauses come first, then declared relations (non-members before
  members, and extends before implements for each declaration), ordinary
  occurrences, and field occurrences. Keep the original order within
  each group even when several spellings lead to it. Visit an entry once
  per seed when several spellings select it. At a shared source position,
  stronger evidence still replaces weaker evidence and the first site
  wins a tie. This preserves which evidence owns the site and which
  declaration can be followed at the next depth. Keep the existing
  clause rules for suppressing ordinary uses at trait terminals and
  excluding qualifiers of proven relations.
- Keep access to the full occurrence list by source position for evidence
  that needs context from a different name. For example, identifying the
  qualifier in `demo::parse::parse()` needs the nearby longer path. Use
  the existing position order to restrict that check to its current
  search window, with the same matching rule.

Name grouping decides what to examine. The same resolver rules decide
which declaration a use refers to, whether a reference to a removed
declaration is dangling, and which evidence to report.

> **Review note.** The profile already identifies the repeated work this
> fix targets. Carrying out the changes on the existing file loop keeps
> the evidence order and recovery rules easy to verify. Any later
> consideration of parallel search can start from the measured cost of
> the remaining work.

## What must not change

- On identical inputs, JSON, JSON Lines, and the plain listing match byte
  for byte. Preserve the library's evidence order, confidence tiers,
  routes, limits, dangling uses, and the declarations followed at deeper
  levels. Keep CLI exit status and existing cache fallback notices.
- The same reports are produced with cold, warm, disabled, and unusable
  caches. The existing cache schema, projection format, stored analysis,
  and extractor revision continue to serve existing cache entries.
- The package scope, compatible languages, and search depth keep their
  current meaning for both commands. `--count` and `--no-dependents`
  continue to bypass the dependent search.

## Acceptance

- **Report parity.** Use the existing CLI fixtures and comparisons for
  `hug blast-radius` and incoming `hug refs`, including the existing
  cache-mode and worker-count checks. Capture a baseline with the old
  binary for any new parity fixture. Compare the seven large-change
  `--depth 2 --json` reports before and after on the same frozen input.
  Record the base commit and preserve the Git index and working-tree
  bytes, including selected untracked files. Run both binaries at the
  same path with the same settings. If the measured snapshot is gone,
  record that and capture the available large change with the old binary
  before using it for both sides of the comparison.
- **Work bounds.** Use the repository's work-counter approach to compare
  the same fixture before and after adding many seeds whose names are
  absent from the candidate files. Keep the matching seeds, candidate
  files, and their evidence fixed. Count executions of name
  match queries separately from per-key trust checks. A many-name
  request can add batches, with a number of queries bounded by the
  projections and batches. Count the entries examined in candidate
  evidence indexing and matching, so a whole-list scan inside the seed
  loop fails the test even if the index was built once. Work for
  genuinely matched seed and site pairs can still grow. Use an isolated
  test database and deterministic counts.
- **Warm timing.** Record one warm before-and-after sample for the
  already measured `darkmatter/lib` case on the same host, using
  `--depth 2 --json`. Reuse the fixed input from the report comparison
  and record the command, input, and timings in the implementation log.
  This documents the size of the improvement. Acceptance uses the
  report and work checks.

## Tests

- Exercise same-name seeds, re-export spellings, renamed imports, and a
  name matched through multiple spellings. Each seed keeps its own
  evidence without listing the same site twice.
- Cover renamed module members from `require` and dynamic `import()`,
  including a computed member. Check the loader fallback on warm and
  uncached runs, including when the text names the member and the name
  indexes do not.
- Reuse the cache damage tests for missing, stale, or miscounted markers.
  Check that a trusted empty answer prunes a file, an untrusted answer
  triggers analysis and repair, and identical source bytes at different
  paths still keep their own report attribution.
- Preserve evidence at a shared position, including an authored trait
  or base clause and an ordinary use, and field shorthand that also reads
  a local. Reuse the existing recovery, removed declaration, and depth
  fixtures to check which sites become dependents.
- A level with no seeds or no compatible files returns without a name
  lookup. When trusted indexes rule out all relevant files, skip full
  analysis.

## Documentation

- Update the cache section of [Blast Radius](tree-hugger/docs/blast-radius.md)
  and the [Cache Design name index section](tree-hugger/docs/cache-design/entry-format.md#name-indexes).
  Explain what an empty result from trusted indexes can skip and when a
  file still needs analysis.
- Update the `tree-hugger` repo skill's description of the search and
  cache lookup. Put the measured cost of the large change in the
  implementation log with its workload.

## Non-goals

- Cross-package reference search and a persistent store for resolved
  references.
- Changing how the resolver binds a use, how it parses a candidate, or
  how it assigns search work to threads.
- Changing public options or report content.

## Rulings

On 2026-12-06 the author decided this fix lands before the feature that
reports runnable tests (`2026-12-04-runnable-test-dependents`). That
feature follows dependents through additional levels to reach tests.
Landing the search change first gives the test walk the same per-level
indexing and lets the two changes be verified independently.

## Open Questions

None.