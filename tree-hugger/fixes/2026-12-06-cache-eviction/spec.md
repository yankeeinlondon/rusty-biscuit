---
kind: fix
created: 2026-12-06
status: draft-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-12-04-blast-radius
    - 2026-12-06-blast-radius-search-loops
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

# Symbol cache: remove analyses nobody uses, and give the space back

## Why this exists

The symbol cache only grows. Every edit to a file stores a new analysis and
leaves the old one, and a tree-hugger change that alters extraction orphans
every stored analysis at once. Nothing is ever removed.

Measured on 2026-12-06 on one developer's machine: `~/.tree-hugger.db` was
427 MB for 5,660 stored analyses (about 75 KB each), every one of them last
used within the previous three days. It grew from 235 MB to 427 MB in one
afternoon of `hug blast-radius` runs.

`2026-12-04-blast-radius` makes this more urgent: Claudine will share the
database (its ruling 11), run the search at every phase of an
implementation, and may be installed without `hug`.

## What exists today

The removal is already written and tested, but no command reaches it:

- Each stored analysis records when it was last used, and a hit updates it
  (`touch` in `tree-hugger/lib/src/cache/symbol_cache.rs`).
- `collect_if_due` in `tree-hugger/lib/src/cache/store/mod.rs` removes every
  analysis idle for 30 days (`IDLE_SECONDS`) that no recorded path maps to.
  It runs at most once a day per database, and a one-hour claim stops two
  processes from collecting at once.
- It is only called from the scope reconciliation, which no command calls.
  It carries `allow(dead_code)` outside tests. This is also why the
  `package` and `file` tables are empty.
- No code shrinks the file. SQLite reuses the pages a delete frees, but the
  file on disk never gets smaller, and `hug cache clear` leaves it at its
  largest size.

`tree-hugger/docs/cache-design.md` marks the 30-day removal **planned**.

## What changes

1. **Collection runs from the library, on ordinary use.** A process that
   used the cache asks whether a collection is due when it finishes with the
   database. It does not depend on scope reconciliation, and it is not a
   `hug` feature: any binary that links tree-hugger collects, so a machine
   with only Claudine installed is covered.
2. **Collection never slows a command.** It runs after the command's own
   reads and writes, removes in bounded batches so the write lock is held
   briefly, and stops without error when the database is busy. A collection
   that did not finish is not recorded as done, and the next run continues.
3. **The file shrinks.** Space freed by a collection is returned to the
   file system: new databases are created with incremental auto-vacuum, and
   a collection that removed rows releases the freed pages. An existing
   database is converted the first time it is pruned by hand (item 4).
4. **`hug cache prune`** collects now, whatever the daily schedule says.
   `--idle-days <n>` overrides the idle period for that run, and the command
   compacts the file fully. It prints what it removed and the size before
   and after. `hug cache clear` also compacts.
5. **A 2 GB ceiling.** When the database is still above 2 GB after the
   idle rule, the least recently used analyses are removed until it is
   under. An analysis used during the current run is exempt, so a single
   run that needs more than the ceiling still completes and stays cached.

A removed analysis is only ever a cache miss later. Output never depends on
what was removed.

## What must not change

- The identity checks: a file that is not a Tree Hugger database of this
  layout is never modified, by collection or by `prune`.
- An analysis written by another tree-hugger build is removed by the same
  idle rule and no other. The key does not say which build wrote it, and
  another installed binary may still be using it.
- A command's result when collection fails. A failed collection is reported
  with `--verbose` only.
- An analysis used during the current run is never removed by that run.

## Acceptance

- With a clock the test controls: an analysis idle past the period is
  removed by an ordinary cached query, with its sections and name-index
  rows; one used within the period is kept; a second run within a day does
  not collect again.
- Two processes that are both due: exactly one collects.
- A collection interrupted by a busy database leaves the database valid, and
  the next run finishes it.
- A database above the ceiling whose analyses are all within the idle
  period is brought under it, least recently used first, and an analysis
  the collecting run used is kept.
- The file is smaller on disk after a collection that removed most of a
  database, and after `hug cache clear`.
- `hug cache prune` on a missing database succeeds and creates nothing; on
  an unrecognized file it exits 1 and changes nothing.
- A test binary that links only the library, with no `hug` code, collects.
- The `allow(dead_code)` on the collection path is gone.

## Documentation

- `tree-hugger/docs/cache-design.md`: replace the **planned** note with the
  behavior, the idle period, and how to prune by hand.
- `tree-hugger/docs/cli.md`: `hug cache prune`.
- `tree-hugger/docs/cache-design/entry-format.md`: the `package` and `file`
  tables stay **planned**; say that collection does not depend on them.
- The `tree-hugger` repo skill and the caller skill, where they describe
  cache maintenance.

## Non-goals

- Recording paths (`package` and `file`), or using them to skip hashing.
- A per-repository database.
- Any change to the key, the sections, or what a lookup returns.
- Collection by a background process. Rendezvous may take this over later;
  the in-process rule must be sufficient without it.

## Rulings

Decided by the author on 2026-12-06.

1. **The database is bounded by age and by size: 30 days idle, and a 2 GB
   ceiling.** The idle rule does the routine work and the ceiling
   guarantees a bound. Above the ceiling, the least recently used analyses
   go first.

    Nobody has measured steady-state growth; the one data point is 427 MB
    after three days of heavy use, most of it the first fill.

    Rejected: 30 days idle only (no upper bound; a month of large refactors
    could reach several gigabytes before anything is removed), and a
    shorter 14-day idle period only (a checkout left alone for two weeks
    starts cold, and there is still no hard bound).
