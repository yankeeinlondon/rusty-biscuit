---
agent: "claude"
model: "claude-fable-5-2"
repo: "rusty-biscuit"
created: "2026-12-04"
scope: "DMLS runtime performance and DMLS test-suite performance"
commit: "a27d291b2 plus the worktree's uncommitted changes (branch feat/fix-sequence)"
host: "AMD EPYC 9175F (16 cores, 64 GiB), Linux 7.0, rustc 1.98.1"
---

# DMLS performance review

DMLS has two performance problems that were introduced today and four that are
older. All six are narrow: each is one function or one design choice, and each
has a measurement behind it.

| # | Problem | Measured cost | Since |
| --- | --- | --- | --- |
| 1 | Opening any document prepares the whole embedded user-event catalog | First diagnostics 70 ms → 730–810 ms; resident memory 42 MB → 228 MB; 1.4 s of CPU added to about 1,440 tests | 2026-12-04 (`cd2c20d6d`) |
| 2 | HTML reference extraction parses the document into an AST ten times | 90% of cold-index CPU (150 CPU-seconds for 7,168 files); 142 ms per keystroke in an 89 KB document | older |
| 3 | `def_at_path` deep-clones the effective schema once per frontmatter entry | About 35% of dispatch-thread CPU while editing a Claudine lifecycle document | older |
| 4 | Every keystroke re-validates and re-publishes every open document | 53 ms with 1 document open, 179 ms with 20 | older |
| 5 | No coalescing of queued changes | 20 queued changes: 20 full refreshes, 1.06 s to the last diagnostics | older |
| 6 | The overlay is rebuilt for every request | 14 of the 15 ms of a semantic-tokens request; 28 of the 37 ms of a hover | older |

The test suite's problem is almost entirely item 1. DMLS is 12% of the
Darkmatter area's tests and 72% of its test-seconds.

## How this was measured

- **Binaries.** `target/release/dmls` built from this worktree (2026-12-04
  18:30), compared with the installed `~/.cargo/bin/dmls` built 2026-11-20.
  Test timings use the debug test binaries already in `target/debug/deps`,
  built 2026-11-30 through 2026-12-04 17:59; nothing was rebuilt for them.
- **Latency.** `measure/latency-driver.py` is a framed-stdio LSP client. It
  opens documents in this repository (7,168 listed Markdown files, 545 YAML),
  types single characters with full-text sync, sends requests, and reads the
  server's `request complete` log lines for stage times.
- **Profiles.** `measure/gdb-sampler.py` interrupts a process every 10–150 ms
  under `gdb` and records every thread's stack; `gdb-sampler-summary.py`
  reports the share of on-CPU samples that include each function. The host has
  no `perf`. Shares are reliable; absolute times under the sampler are not.
- **Tests.** One `just test` run of the Darkmatter area (19,674 tests, 617 s
  wall, started 18:08), read from its JUnit report, plus single tests run
  alone with `measure/cpu-time.py`. Another session's run has since replaced
  that report.
- **Static audit.** Three read-only passes over the keystroke path, the
  startup/index/worker paths, and the test infrastructure. A claim from those
  passes that I did not measure is marked **unmeasured**.

**Limits.** The host ran other sessions' builds and tests throughout (load
average 20–39 on 16 cores), so wall times are inflated and noisy. Where it
matters I give process CPU time, which matched wall time to within a few
percent for the single-threaded dispatch work. Everything is one Linux host;
nothing here was measured on macOS or Windows.

## Runtime findings

### R1. Opening a document prepares the whole embedded user-event catalog

`OverlayCache::schema_for` calls `select_host`, which builds the built-in
host's lifecycle profile, which calls
`darkmatter::lifecycle::host_profile::builtin_error_codes`
(`darkmatter/lib/src/lifecycle/host_profile.rs:198`). That function asks for
`user_events::catalog::embedded_catalog()`, which parses all 153 embedded
templates and compiles a facts schema for each, to read the names of each
template's detail fields. `git log -S embedded_catalog` on
`darkmatter/lib/src/lifecycle/` gives one commit, `cd2c20d6d` (2026-12-04).
The catalog's own comment says the CLI avoids this by preparing only the
template it selects.

Tiny workspace (two 13-line documents), release build, three runs:

| | 2026-11-20 build | Current build |
| --- | --- | --- |
| `didOpen` to first diagnostics | 70 ms | 727–810 ms |
| CPU at that point | 0.04 s | 0.73–0.77 s |
| Resident memory | 42 MB | 228 MB |
| Keystroke (median) | 2.9 ms | 4.8–5.6 ms |

In this repository the first diagnostics moved from 318 ms to 997 ms, and
resident memory after startup from 84 MB to 270 MB. I did not confirm that
the extra 186 MB is the retained catalog; nothing else changed in the tiny
workspace, but a heap profile has to say so (spike S3).

### R2. HTML reference extraction parses the document ten times

`extract_all_references` (`darkmatter/lib/src/markdown/reference/graph.rs:1464-1475`)
calls ten extractors, one per tag kind. Each calls `collect_from_html_nodes`,
which calls `visit_html_elements`, which calls `output::parse_mdast(content)`
on the whole document (`darkmatter/lib/src/markdown/reference/html.rs:94-103`,
`189-199`). `inert_ranges` returns early when the text holds no `<`; the ten
extractors do not.

DMLS runs this in `index_document` for every indexed file and on every
`didChange`.

- **Cold index.** `dmls --bench-index .`: 18.9 s to fill the store for 7,168
  files (136 MB), 158 CPU-seconds, on both builds. The profile puts 89.5% of
  on-CPU samples in `collect_from_html_nodes`. SQLite, hashing, file reads,
  and the frontmatter parse together are under 2%.
- **Keystroke.** In `darkmatter/docs/lsp/indexing.md` (89 KB, no schema) a
  keystroke costs 142 ms median. In the 22 KB lifecycle document below it is
  22% of dispatch-thread CPU.
- **Not counted anywhere.** `index_buffer` has no request-timing stage, so
  this time is the unexplained gap between `elapsed_ms` and the stage fields.

The same function serves `md`'s reference graph, so the fix is in the library.

### R3. `def_at_path` clones the effective schema per frontmatter entry

`frontmatter_authoring` (`darkmatter/dmls/src/overlay/schema.rs:226`) loops
over every frontmatter entry and calls `def_at_path`, whose first statement is
`let mut shape = root.clone()` (`schema.rs:874`). `merged_inline_shape` clones
again at each ancestor. With Claudine's lifecycle schema the shape is large,
and `prompts/_implement/implement-plan.md` has 150 frontmatter lines.

In the release profile of that document (startup, 150 keystrokes, 50 hovers),
`frontmatter_authoring` is 34.6% of dispatch-thread on-CPU samples, and inside
it 46% is `malloc` and 24% is drop glue. It runs on every overlay build, so it
is paid by every request (R6) and for every open document on every keystroke
(R4).

### R4. Every keystroke refreshes every open document

`didChange` calls `refresh_all_diagnostics` (`router.rs:3197-3200`,
`1272-1278`). `index_source` already computes the edited document's
dependents, and `index_buffer` discards them (`router.rs:810-817`).

Typing in the body of `implement-plan.md`, release build:

| Open documents | Keystroke median | Publishes per keystroke |
| --- | --- | --- |
| 1 | 53 ms | 1 |
| 3 | 72 ms | 2.9 |
| 5 | 79 ms | 4.8 |
| 10 | 110 ms | 9.8 |
| 20 | 179 ms | 19.4 |

That is about 47 ms plus 6.6 ms per open document. The 2026-11-20 build gives
the same figures (51, 62, 81, 107 ms), so this is not new.

At one open document the server's own stages account for 30 of the 52 ms
(overlay build 21 ms, of which schema assembly 6 ms; providers 9 ms). The
other 22 ms is unstaged: `index_buffer` (R2), the live graph rebuild, and
publishing.

A body-only edit also misses the per-document schema cache, because the cache
key hashes the whole text (`overlay/mod.rs:2119-2123`). The 6 ms of schema
assembly per keystroke is that miss.

### R5. Queued changes are not coalesced

The dispatch loop is strictly serial (`router.rs:1881-1953`).
`diagnostics.debounce_ms` is carried in the configuration and never read
(`diagnostics/scheduler.rs`). `$/cancelRequest` only removes requests parked
on the index build or a registry job.

Twenty `didChange` messages sent back to back produced 20 publishes and took
1,063 ms to reach the last version's diagnostics (2,728 ms in the 89 KB
document). An editor that sends a change per keystroke therefore falls behind
a fast typist as soon as one refresh exceeds the gap between keys, which R4
reaches at about 10 open documents.

### R6. The overlay is rebuilt for every request

`with_document_over` (`router.rs:1008-1048`) calls `for_document_timed` for
each request. Per request, release build, one open document:

| Request | Median | Of which overlay build |
| --- | --- | --- |
| hover | 37 ms | 28 ms |
| completion | 29 ms | 28 ms |
| code action | 23 ms | 13 ms |
| semantic tokens (full) | 15 ms | 14 ms |
| document symbols, links, folding | 14–15 ms | 14 ms |

Hover and code action also recompute the document's diagnostics
(`router.rs:2778`, `2892`); in the profile, hover's own samples are almost all
`diagnostics_under` and `dsl::diagnostics`.

Hover went from 27 ms to 37 ms and code action from 14 ms to 23 ms between
the 2026-11-20 build and today. I did not find which change did it.

On a cache hit the overlay still reads and hashes each dependency file that
is not open and probes each `$schema` candidate (`yaml_document.rs:268-272`,
`overlay/mod.rs:2246`). **Unmeasured**: I did not count the reads.

### R7. Watched-file events

One watched-file notification for one saved Markdown file takes 69–79 ms on
the dispatch thread, schedules a workspace registry pass (114 probes, all
fresh, 33–38 ms on the worker), and drops the repository's resolution
context: 14 notifications caused 14 context builds. `context.rs:235-250`
drops every context keyed at an ancestor of the changed path, although only
manifests and `.git` feed a context.

A 2,000-path notification took 620 ms. A `.git/HEAD` event re-prepared all
114 registries (120 ms on the worker).

These are acceptable alone. They add to R4, since each also refreshes every
open document.

### R8. Memory

| Point | Resident |
| --- | --- |
| Tiny workspace, one document (2026-11-20 build) | 42 MB |
| Tiny workspace, one document (current) | 228 MB |
| This repository, one document | 270 MB |
| This repository, 20 documents | 413 MB |
| After the first index build | 913 MB |
| `--bench-index` cold fill peak | 568 MB |

The 500 MB added by the index build was still resident after the build
finished. I did not determine whether it is live data or freed memory the
allocator kept.

### Smaller items from the static audit (unmeasured)

- The workspace walk is single-threaded and canonicalizes every listed file
  (`workspace/discover.rs:127-169`). It took 140–227 ms here.
- Any `.gitignore` event re-walks the workspace on the dispatch thread
  (`router.rs:3240`), and server-rescan mode walks twice on every save.
- Every store-backed request loads every row hash, and `workspace/symbol`
  decodes every heading row (`index_store/store.rs:271-344`). Warm, at 7,168
  files, symbols took 86 ms and references 68 ms.
- Trigger-registry scopes are keyed by document path and never evicted
  (`overlay/registry.rs:710`).
- The frontmatter is parsed about ten times in one refresh on a schema miss,
  four of them by `FrontmatterAst::parse`.
- Text sync is `FULL` (`capabilities.rs:76`).

### What is working

- Warm restart: revalidating 7,168 unchanged files takes 49–64 ms.
- The live graph rebuild is 4% of dispatch CPU.
- Trigger registries and host loads stay off the dispatch thread; the
  workspace pass merges repeated schedules.
- A session's fixed cost is small: before today's regression a full
  session test used 0.06–0.07 s of CPU.

## Test-suite findings

### T1. The suite pays R1 once per test process

nextest runs each test in its own process, so each one that builds an overlay
prepares the embedded catalog again, in an unoptimized `darkmatter`.

From the 18:08 run:

| Binary | Tests | Test-seconds | Median |
| --- | --- | --- | --- |
| `darkmatter-lsp::l1` | 1,430 | 5,282 | 3.63 s |
| `darkmatter-lsp` (unit) | 997 | 897 | 0.04 s |
| `darkmatter` + `darkmatter::l1` | 14,098 | 1,493 | 0.04–0.10 s |
| `darkmatter-cli` + `::l1` | 3,114 | 949 | 0.04–0.20 s |

DMLS is 2,434 of 19,674 tests and 6,179 of 8,622 test-seconds. The
distribution is bimodal: 1,437 DMLS tests took over 1 s and nearly all the
rest under 0.1 s.

The same tests alone, CPU time:

| Test | 12-03 binary | 12-04 binary |
| --- | --- | --- |
| `lsp_session::a_claimed_unparseable_trigger_envelope_…` | 0.07 s | 1.43 s |
| `current_member_diagnostics::a_host_without_the_extension_…` | 0.07 s | 1.50 s |
| `providers::frontmatter::composition_tests::composition_continuation_recovery_…` (unit) | 0.07 s | 1.48 s |
| `claudine_schema_discovery::a_misspelled_long_form_key_…` | 1.59 s | 3.16 s |

The debug profile of the unit test puts 92.8% of its CPU in
`embedded_catalog`, reached from `select_host`. At 1.4 s for 1,437 tests that
is about 2,000 CPU-seconds per run, most of the DMLS total once contention on
a busy host is allowed for. The slow-test log agrees: before today it holds
almost no DMLS entries, and the latest run added 19 at 10–11.7 s.

### T2. Tests under a registered Claudine host prepare its bundle per process

About 120 tests (`claudine_schema_discovery`, `claudine_editor_parity`,
`registered_error_codes`, `claudine_task_guards`, `claudine_schema_key_parity`,
`current_member_diagnostics`, and others) write the frozen Claudine bundle
into a temporary directory and let the server prepare it. That cost 1.1 s of
CPU on 11-30 and 1.6 s since 12-02. The profile puts 94% of it in
`config::registration::load_registrations` on the registry worker
(`declared_types` 58%, `prepare_members` 28%). These are the tests that reach
8–11 s under load.

The same load is what a user's server does at startup for a registered host,
so it is a runtime cost too; I did not measure it in release.

### T3. Build and link cost is unmeasured

The l1 test binary is 467 MB, the unit-test binary 434 MB, and the debug
`dmls` 424 MB. `target/debug` holds 59 `libdarkmatter` rlibs of about 278 MB
each. I did not measure the edit-to-first-test time, because that needs a
source change in a worktree other sessions are building in.

### Checked and found small

- Process launch: running the 467 MB binary with a filter that matches
  nothing takes 10 ms.
- Session setup and the `flush_server` barrier (which builds an on-disk
  index store in about 300 tests): a whole session test was 0.06–0.07 s of
  CPU before the regression, so there is little to recover.
- Fixed sleeps: three tests, about 1 s in total.

## Recommended spikes

Ordered by expected return. S1–S3 are fixes whose size is the only open
question; S4–S6 need a design decision; the rest establish facts.

| Spike | Question | Success looks like |
| --- | --- | --- |
| **S1. Embedded catalog off the open path** (R1, T1) | Can `builtin_error_codes` get its code-to-detail-names table without preparing 153 templates: a table generated at build time, or the header-only parse the catalog already uses for severity? | Tiny-workspace first diagnostics back near 70 ms; DMLS test-seconds back near the pre-regression level. A work-counter test that fails when opening a document prepares the catalog. |
| **S2. One-pass HTML reference extraction** (R2) | Parse once and run all ten classifiers in one visit, with the `<` early return. Then: is `parse_mdast` itself the right parser here, or can the extractors use the scan the indexer already does? | Cold fill for this repository under 30 CPU-seconds; the 89 KB keystroke under 30 ms; `md` reference-graph output unchanged. |
| **S3. Heap attribution** (R1, R8) | What holds the 186 MB added at first open, the 7 MB per open document, and the 500 MB left after an index build? | A per-owner table from a heap profiler on Linux, and a decision on which to release or avoid. |
| **S4. Borrow instead of clone in `def_at_path`** (R3) | Walk the shape by reference and clone only the leaf definition. | `frontmatter_authoring` under 2% of dispatch CPU in the same profile; overlay build for `implement-plan.md` roughly halved from 21 ms. |
| **S5. Refresh only what an edit can change** (R4) | Which diagnostics of document B depend on the text of open document A? Refresh the edited document plus `dependents_of` and sequence targets. | Keystroke time flat from 1 to 20 open documents, with a test that an edit to a transcluded file still updates its includer. |
| **S6. Latest-version-wins** (R5) | Drain the queue before refreshing, keep the last `didChange` per document, answer cancelled requests without running them. Does any client depend on diagnostics for every version? | The 20-change burst produces one publish in about one refresh's time. |
| **S7. Overlay memo per document version** (R6) | Keep the built overlay and its diagnostics keyed by URI, version, and the registry, host, and slot generations. What invalidates it besides those? | Semantic tokens and document symbols under 2 ms, hover under 10 ms on `implement-plan.md`. Bisect the 27 → 37 ms hover change on the way. |
| **S8. A session benchmark that runs in CI** (all) | `--bench-index` covers the store only. Turn `measure/latency-driver.py`'s scenario into `dmls --bench-session` or a criterion-style bench with a frozen corpus, and add a request-timing stage for `index_buffer`, the graph rebuild, and publishing. | Item 1 would have failed a check on the day it landed; the 22 ms unstaged gap is attributed. |
| **S9. Claudine bundle preparation** (T2) | Where do `declared_types` and `prepare_members` spend their time, what does it cost in release at server startup, and can a prepared bundle be cached on disk by content hash? | A release figure for host load; the 120 Claudine-hosted tests under 0.5 s of CPU each. |
| **S10. Context invalidation scope** (R7) | Drop a resolution context only for manifest and `.git` paths. Does anything rely on the broader drop? | Zero context builds across 20 saves of an ordinary document; the per-save handler under 20 ms. |
| **S11. Edit-to-test time** (T3) | Time `just test-slice` after a one-line change in `dmls/src` and in `darkmatter/lib/src`, with `cargo --timings`. How much is linking three 420–470 MB binaries? | A measured build, link, and run split, and whether a smaller debug-info setting or a split of the l1 binary is worth it. |
| **S12. Scale check** (smaller items) | Re-run the driver on the `large-20k` and `dense-5k` synthetic corpora for the graph rebuild, the workspace walk, and store-backed requests. | Each O(listed) cost has a number at 20,000 files, or is confirmed negligible. |

S1 and S2 are independent of everything else and should go first. S4 is a
few lines. S5, S6, and S7 overlap: each removes repeated overlay builds, so
measure them in that order and re-profile between them.

## Files

- `measure/latency-driver.py`: the LSP latency scenario (`--watch` adds the
  watched-file phase, `--no-index` skips the index build).
- `measure/gdb-sampler.py`, `measure/gdb-sampler-summary.py`: the stack
  sampler and its summary.
- `measure/cpu-time.py`: wall, user, and system time of one command.
