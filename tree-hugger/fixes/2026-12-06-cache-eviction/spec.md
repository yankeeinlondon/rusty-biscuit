---
kind: fix
created: 2026-12-06
status: planned
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-06
review-iterations: 0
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
open-rulings: []
---

# Symbol cache eviction and disk space reclamation

## Why this exists

Tree Hugger stores file analyses by content. Editing a file creates a new
entry and leaves the old one available for other checkouts with the same
bytes. A change to what Tree Hugger extracts creates new keys even for files
whose bytes stayed the same. Ordinary use never removes the old entries.

On December 6, 2026, one developer's cache grew from 235 MB to 427 MB in an
afternoon of `hug blast-radius` runs. It held 5,660 analyses averaging about
75 KB each, all used within the previous three days. The sample shows why
the 30-day idle rule alone cannot contain a burst of growth.

The shared-cache decision in `2026-12-04-blast-radius` makes this more urgent.
Claudine will run the search at each implementation phase and share the
same database as `hug`. Maintenance must also happen when Claudine is the
only tool installed.

## What exists today

- A full cache hit queues a last-use update, and publishing an analysis
  records its use. A blast-radius search can also use stored name indexes
  to skip analyzing a file. That lookup leaves the timestamp untouched
  even when it successfully rules the file out. [Tree Hugger's cache
  handle and name lookups](tree-hugger/lib/src/cache/symbol_cache.rs)
- A tested but unused collection path removes missing or idle scope
  records and analyses idle for 30 days that have no recorded path. Only
  scope reconciliation calls it, and normal commands do not reconcile
  scopes. The current collector deletes eligible rows in one transaction.
  [Tree Hugger's `collect_if_due`, which schedules collection](tree-hugger/lib/src/cache/store/mod.rs)
  [Tree Hugger's cache writer](tree-hugger/lib/src/cache/store/writer.rs)
- `hug cache clear` deletes cached data in one transaction and keeps the
  database file openable at the same path. SQLite can reuse the freed
  pages, but the current command never asks it to shrink the file.
  [Tree Hugger's cache maintenance commands](tree-hugger/docs/cli.md#cache)

## What changes

### Collect through the library

A cache-enabled request that used the database gives the Tree Hugger
library a chance to collect when the request finishes. A library caller
can finish a request explicitly, including when it keeps a cache handle
for reuse. Releasing a request-owned cache also gives the library that
chance. Make the CLI finish cached work on paths that exit directly,
including when a report already has a nonzero exit status. A cache
handle that was never used, `--no-cache`, `hug cache path`, and
`hug cache dump` leave this work untouched. Path lookup and dump keep
their current behavior, and dump remains read-only.

Last use includes a served analysis, a successful publication, and a
trusted index answer, including a trusted answer with no matching names.
A missing or untrusted index that provides no answer does not count.
Keep updates batched and flush pending updates before considering
eviction. Older updates must not move the last-use time backwards.
Protect the keys used by the request finishing maintenance, including
ones it served entirely from the name index. That protection applies to
its own automatic eviction. Another process may cause a later cache miss.
Deletion is safe only with the exclusive access described in
[Delete only with exclusive access](#delete-only-with-exclusive-access).

Eviction takes place inside Tree Hugger after the request's ordinary
cache work. A request with no work due checks eligibility without
taking a write lock for maintenance. When work is due, put a fixed
budget on each automatic pass and on each transaction's deletion and
page reclamation work. Yield the write lock between batches. Try the
maintenance lock without waiting and defer work if SQLite is busy.
This bounds the work added to a request. Disk I/O on a due pass can
still add time.

### Decide what to remove

- **Idle age.** Remove analyses last used at or before the cutoff, 30
  days before the pass started. A completed automatic age pass is due
  again 24 hours later. Automatic passes do not inspect checkout roots
  or require recorded paths. Leave the planned scope inventory dormant.
  A legacy mapping, if present, protects its analysis under both rules.
- **Size pressure.** 2 GB (2,000,000,000 bytes) is the target that
  cleanup works toward. Publication never checks it, refuses to store
  an analysis, or evicts. Every eligible request can address size
  pressure even when the age pass is not due. Remove eligible idle
  analyses first, then the least recently used eligible analyses until
  the occupied size is at or below the target, there are no eligible
  rows left, or automatic maintenance reaches its work budget. Break
  equal timestamps by analysis key. Use the same rules across extractor
  revisions. An older binary may still use an analysis a newer build
  cannot read.
- **Above the target.** The occupied size can stay above 2 GB when one
  request's protected analyses exceed it, when the same oversized
  working set keeps being used, or while other connections keep
  maintenance from running. For example, a search that needs 2.3 GB
  finishes with all of its analyses cached. A later request or an
  explicit prune removes them in least-recently-used order.
- **Measure occupied pages.** Multiply SQLite's page size by the
  difference between the total and free page counts. This includes
  indexes and other database overhead. The size rule applies to the
  main database and excludes SQLite's temporary write-ahead log and
  shared-memory files. [SQLite page accounting](https://www.sqlite.org/pragma.html#pragma_freelist_count)

> **Reader's note.** Deleting analyses can leave the main file the same
> size until SQLite removes the freed pages. Using file length to choose
> what to evict could discard useful entries after enough space has
> already been freed for reuse.

### Delete only with exclusive access

Tree Hugger uses a generation number to ensure a name-index repair or
the replacement of a damaged row still targets the analysis it read.
Deleting a row lets the same key start again at generation 1, so a
delayed repair from another connection could attach stale index data
to a recreated analysis with different contents. Keep the shared
database layout and close the gap by excluding other connections.
[Tree Hugger's cache writer](tree-hugger/lib/src/cache/store/writer.rs)

After the request's ordinary cache connections finish, acquire SQLite
access that excludes every other open cache connection before deleting
a batch or rebuilding the file. If another connection is open, including
an older `hug`, an automatic pass defers without a diagnostic. `hug
cache prune` and `hug cache clear` exit 1 and report that the database
is busy, without changing cached data. Maintenance can fall behind while
a long-running caller keeps the database open.
[SQLite exclusive access in write-ahead logging mode](https://www.sqlite.org/wal.html#noshm)

A `clear` from an older build can still delete during an open scan
under its own rules. During a mixed-version rollout, use the updated
command to clear the shared cache.

Select and delete candidates under the same write transaction, so a
completed touch or replacement that precedes the transaction is taken
into account. Remove each analysis with its sections, name indexes and
index completion markers. A normal lookup that encounters an evicted
analysis recomputes it and returns the same result as an uncached lookup.

Share one maintenance claim per database across processes and use the
existing one-hour expiry to recover from a crashed owner. Verify the
claim still belongs to the current pass before each batch and when
recording completion. An interrupted pass keeps committed deletions
and leaves unfinished work eligible on a later request. Release the
claim on a clean stop or let it expire if the database is still busy.
Mark the daily age pass complete only when its age work is exhausted.
Size cleanup and disk space reclamation can
continue independently after that. A manual pass leaves the daily
age schedule as it was.

### Give disk space back

Create new databases with SQLite's incremental auto-vacuum enabled
before creating tables. Automatic passes reclaim a bounded number of
free pages, including pages left by an earlier pass. SQLite may need to
finish moving committed data from its write-ahead log into the main
file before the file length changes. If that step is blocked, leave
reclamation eligible for another pass. Separate progress on reclaiming
space from deciding to evict rows, so pending reclamation alone never
causes another eviction. Legacy databases with auto-vacuum disabled can
reuse freed pages immediately. Their main file shrinks after an explicit
compaction. [SQLite auto-vacuum](https://www.sqlite.org/pragma.html#pragma_auto_vacuum)
[SQLite write-ahead logging and checkpoints](https://www.sqlite.org/wal.html#checkpointing)

### Manual maintenance

`hug cache prune` uses the configured database, following the same
`TREE_HUGGER_DB` and home-directory rules as `hug cache clear`. It
skips the daily schedule, applies the idle rule and the size policy,
then fully compacts the database. It never scans or parses source or
unlinks the database. For example:

```sh
hug cache prune --idle-days 7
```

`--idle-days` accepts a nonnegative whole number of days that can be
converted to seconds without overflow. Invalid arguments exit 2.
Omit the option for the 30-day default. With zero days, any entry last
used at or before the start of the pass meets the age rule. The
override changes only the idle cutoff for this invocation. Size pressure
can still remove newer entries.

On success, print the number of analyses removed and the main database
file size in bytes before and after maintenance to stdout. A missing or
empty database succeeds with a zero summary and creates nothing. A
foreign, corrupt, unreadable or unknown-layout file fails with exit 1.
Verify the database before changing it. If contention or an I/O error
stops the manual operation, exit 1 and say on stderr which step failed
and whether deletions already committed. Retrying is safe. If only
compaction remains, the retry still compacts even when there are no
more rows to delete.

Use SQLite's in-place `VACUUM` for the explicit rebuild and enable
incremental auto-vacuum on a legacy database during that rebuild.
Finish writing the changes to the main file before reporting successful
compaction. Keep the database's application identity and its layout,
so older and newer builds can still open the file. SQLite can require free disk space up to twice
the original database size for a rebuild, so keep it off the automatic
path.
[SQLite's VACUUM command](https://www.sqlite.org/lang_vacuum.html)

`hug cache clear` keeps its one-transaction deletion, silent success,
and no-create behavior. It now needs the same exclusive access as
eviction, so it exits 1 and reports a busy database while another
connection is open, where it used to delete during an open scan. It holds its maintenance claim through both
deletion and the compaction attempt that follows. A failed delete still
exits 1 without changing the cached data. If compaction fails after a
successful delete, keep clear's success and report deferred compaction
on verbose stderr. An explicit `prune` can retry the compaction.

Automatic maintenance never affects report output or exit status. Library
callers can inspect a maintenance failure separately from a query result.
On the CLI, report automatic maintenance failures at most once per
request on verbose stderr. Ordinary deferral because another owner is
active or work is not due needs no diagnostic.

## Acceptance

Use a controlled clock, small test-only limits, and temporary databases.
Keep subprocess tests on a private `TREE_HUGGER_DB` and synchronize lock
and interruption cases explicitly.

- A cached library request removes analyses on the idle cutoff and
  older, including their dependent rows, and keeps newer rows. A second
  request within a day skips age maintenance when there is no size
  pressure. A positive and a negative trusted name-index answer both
  refresh last use and protect the corresponding keys during that
  request's pass.
- Two processes that both find work due do not collect at the same time.
  After a busy stop or budget stop, committed batches remain valid and
  a later request can finish. An expired claim is recoverable and the
  former owner cannot complete work under its stale claim.
- A database over the size limit can trigger maintenance within the
  daily age interval. Idle analyses go first, then eligible recent
  analyses in least-recently-used order, with a stable tie break.
  A request whose own analyses exceed the target finishes with all of
  them cached and none evicted by its own pass. A later request brings
  the occupied size back to the target.
- The new maintenance paths prevent a delayed repair or replacement
  from writing over a new row for the same key. Cover deletion and
  reinsertion with different analysis contents. While another
  connection is open, including one using the legacy code path, an
  automatic pass deletes nothing and defers, and prune and clear exit
  1 as busy with the cached data unchanged.
- The main file shrinks after a large deletion and successful
  reclamation. A blocked checkpoint can be retried without evicting
  more rows solely because the main file is still large. A legacy
  database reuses freed pages and gains incremental auto-vacuum after
  explicit prune. Clear shrinks a populated cache when compaction can
  finish.
- Prune covers the default and overridden age, invalid arguments,
  missing and empty databases, and refusal of unrecognized files.
  If a post-delete compaction fails, the next prune can reclaim the
  space. Path and dump remain read-only.
- A library-only caller triggers maintenance without installing
  `hug`. A CLI request with a nonzero status still finishes
  maintenance and retains its original report and status. A later
  cache miss produces the same analysis as an uncached query.

## Documentation

- Describe the idle policy, size measurement, retry behavior and disk
  reclamation, including when the cache can stay above 2 GB and how to
  reclaim space on demand, in the [cache design](tree-hugger/docs/cache-design.md).
- Add prune's options, output and exit statuses, and describe clear's
  compaction behavior in the [CLI reference](tree-hugger/docs/cli.md#cache).
  Update the [CLI overview](tree-hugger/cli/README.md) and
  [library overview](tree-hugger/lib/README.md) for the new behavior.
- Keep scope inventory marked **planned** in the
  [entry format](tree-hugger/docs/cache-design/entry-format.md). Explain
  the exclusive-access rule, a busy `prune` or `clear`, and clearing
  during a mixed-version rollout in the entry format and cache
  troubleshooting docs.
- Update the Tree Hugger repository skill's cache maintenance guidance.

## Non-goals

- Recording paths or using recorded paths to skip hashing.
- Per-repository databases, changes to analysis keys or sections, and
  changes to what a source query returns.
- A separate process for maintenance. Rendezvous may take this over
  later.

## Rulings

On December 6, 2026, the author chose 30 days of idle time plus a 2 GB
size limit, with least-recently-used removal under size pressure. Age
alone would allow a large refactor to grow the cache unchecked. A
14-day cutoff would also cool checkouts left alone for two weeks
without bounding the size. Steady-state growth has yet to be measured.

Also on December 6, 2026, the author closed the two questions that
decision left open.

- **2 GB is an automatic cleanup target.** A request that needs more
  keeps its analyses cached, and later maintenance or an explicit prune
  brings the cache back down. A hard limit enforced at publication
  would add a coordinated size check to every publish and make the
  largest searches repeat analysis on every run. It still would not
  bound disk use, because of free pages and SQLite's write-ahead log.
  With deletion limited to exclusive access, it also could not make
  room during a request.
- **Eviction keeps the shared layout and deletes only with exclusive
  database access.** Older and newer tools keep sharing one file with
  no migration. The cost is that maintenance can lag behind a
  long-running caller and that the updated `clear` reports busy during
  an open scan. A new layout with a publication identifier that is
  never reused would allow deletion beside other readers, but older
  binaries would refuse the file and run uncached. Revisit it if
  callers hold the database open long enough to starve maintenance.
