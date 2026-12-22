---
spike: S3
spec: 2026-12-04-dmls-hot-paths
question: What holds the 186 MB added at first open, the memory added per open document, and the 500 MB left after an index build?
answer: the first is the prepared catalog, live (164 MB). The third is not live data - the live heap grows 3 MB across an index build, and the rest is freed memory the allocator keeps, almost all of it from the repeated Markdown AST parses. The second is about 3.6 MB of live data per document, most of it private copies of schema shapes, schema JSON, and compiled validators
confidence: high for the first and third; medium for the per-owner split of the second, which comes from one heap profile with partly truncated stacks
date: 2026-12-04
---

## Method

The host has no `heaptrack`, `valgrind`, or `perf`. Two things stood in:

- **Live versus resident.** `measure/s3-driver.py` attaches `gdb` at points of
  a session and calls glibc's `malloc_stats()`, which reports the bytes the
  allocator holds from the system and the bytes in use. It can also call
  `malloc_trim(0)` and read resident memory again.
- **Owners.** A build with the `dhat` crate as the global allocator (scratch
  copy only), reading bytes live at the heap's peak, for a one-document and a
  twenty-document session, and taking the difference.

## Answer

Session in this repository: open the lifecycle document, open 19 more Markdown
files spread across the repository, then force the index build.

| Point | Today: resident | Today: live heap | With S1, S2, S4: resident | live heap |
| --- | --- | --- | --- | --- |
| First document open | 270 MB | 215 MB | 107 MB | 51 MB |
| 20 documents open | 356 MB | 297 MB | 185 MB | 124 MB |
| After the index build | 788–816 MB | 300 MB | 284 MB | 128 MB |
| After `malloc_trim(0)` | 583 MB | 300 MB | 214 MB | 128 MB |

**First open.** Live heap is 215 MB today and 51 MB with the catalog off the
open path. Trimming returns 3–6 MB. The 164 MB is the prepared catalog, held
for the life of the process.

**Index build.** The live heap grows by 3 MB. Resident memory grows by about
440 MB, and the allocator's arena count goes from 12 to 23: the index workers
allocate and free AST trees in their own arenas, and glibc keeps the pages.
`malloc_trim(0)` returns 233 MB of it. With one pulldown-cmark pass instead of
twelve AST parses the growth is 99 MB, of which a trim returns 69 MB.

**Per open document.** 4.3 MB of live heap today, 3.8 MB with the fixes
(resident 4.5 and 4.1 MB). The review's 7 MB per document used a different set
of files. From the heap profile's difference, per document:

| Owner | Live bytes per document |
| --- | --- |
| Cloned `SchemaShape` trees (property definitions, atoms, pattern keys) | about 1.0 MB |
| Cloned schema JSON (`serde_json::Value` maps) | about 0.5 MB |
| Compiled `jsonschema` validators | about 0.5 MB |
| Workspace graph, trigger registry scope, the rest | about 1.6 MB, no single owner above 0.2 MB |

Each open document holds its own deep copy of an effective schema that most
open documents share.

## Decisions this supports

- The catalog memory needs no separate work: S1 removes it.
- The index-build retention needs no separate work now: S2 removes four fifths
  of it. A `malloc_trim` after the build, or an arena limit, is a Linux-only
  measure and is not worth adding for the 70 MB that would remain.
- The per-document copies are the next memory target, and they are the same
  defect as S4: a shared value copied where a reference would do.

## Not determined

- Anything on macOS or Windows, whose allocators retain memory differently.
- The 25 MB by which first-open memory still exceeds the 2026-11-20 build.
