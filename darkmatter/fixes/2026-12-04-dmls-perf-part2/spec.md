---
kind: fix
created: 2026-12-04
status: draft-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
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

# DMLS performance, part 2: do each piece of editor work once

## Why this exists

The performance review at `darkmatter/reviews/2026-12-04-dmls-perf/review.md`
found six runtime problems and recommended twelve spikes. Spikes S1–S4 (the
embedded catalog, HTML reference extraction, heap attribution, and
`def_at_path`) are handled separately. This spec covers what spikes S5–S12
found and what to build from them.

Those spikes share one theme: DMLS repeats work whose inputs have not changed.
With 20 documents open, one keystroke followed by the five requests an editor
sends after it costs 270 ms of dispatch-thread time. A prototype that does
each piece of that work once brings it to 59 ms, without touching the three
problems part 1 owns.

| Scenario (release build, this repository) | Today | Prototype |
| --- | --- | --- |
| Keystroke, 1 document open | 44 ms | 45 ms |
| Keystroke, 20 documents open | 187 ms, 19 publishes | 56 ms, 1 publish |
| Keystroke plus 5 requests, 1 open | 121 ms | 48 ms |
| Keystroke plus 5 requests, 20 open | 270 ms | 59 ms |
| 20 changes sent back to back | 0.9–1.0 s, 20 publishes | 0.1 s, 2 publishes |
| Hover, completion, code action | 21–34 ms | 0.3–0.7 ms |
| Semantic tokens, symbols, links, folding | 13–14 ms | 0.3–1.0 ms |
| One saved file reported by the watcher, 20 open | 370–386 ms | 168 ms |
| Whole driver session, CPU | 47–48 s | 23 s |

The prototype is evidence, not the design. It broke 16 of 2,435 DMLS tests,
and each break names a rule the real change has to keep. Those rules are the
core of this spec.

## How the spikes were run

- **Source.** Commit `a27d291b2`, exported to a scratch copy. The live
  worktree could not be used: other sessions were editing it and it did not
  compile at the time.
- **Prototype.** `measure/spike-router.diff` (181 added lines in
  `dmls/src/router.rs`), switched by a `DMLS_SPIKE` environment variable so
  one binary gives the baseline and each change alone: `n` narrowed refresh
  (S5), `c` coalescing (S6), `m` overlay and diagnostics memo (S7), `x`
  context invalidation scope (S10). It applies cleanly to `a27d291b2`.
- **Driver.** `measure/latency-driver.py`, the review's driver with two
  additions: a cycle of one keystroke plus five requests (semantic tokens,
  document symbols, folding, links, code action), and 20 watched-file
  notifications for one saved file.
- **Scenario.** `prompts/_implement/implement-plan.md` (22.5 KB, 389 lines)
  plus the first 19 pages of `darkmatter/docs/topics/`, 7,168 Markdown files
  listed. Two baseline runs agreed within 5% on every figure except the burst
  (901 and 990 ms).
- **Tests.** `cargo nextest run -p darkmatter-lsp --features
  effects-instrumentation` in the scratch copy: 2,433 of 2,435 pass with no
  flag in 240 s. The two failures are artifacts of the copy (a source-scan
  guard that sees the prototype, and a test that needs the `md` binary).

**Limits.** Everything was measured on one Linux host that other sessions
were loading (load average 9–24), so figures are process CPU time where the
two differ. Nothing was measured on macOS or Windows. The baseline still
carries the review's R1–R3, so absolute keystroke times will fall when part 1
lands; the ratios here will not.

## What the spikes found

### S5. A keystroke refreshes every open document, and most of them cannot have changed

`didChange` calls `refresh_all_diagnostics`. Refreshing only the edited
document and the open documents with a graph edge into it made keystroke time
flat: 50 ms of CPU with 1 document open, 56 ms with 20 (today 45 and 186).

The review proposed refreshing "the edited document plus `dependents_of`".
That is not enough. `dependents_of` follows only `transcludes` and `uses_file`
edges into the document's root node, so it misses:

| What document B shows | Why an edit to A changes it | Covered by `dependents_of` |
| --- | --- | --- |
| A broken-anchor link to `a.md#heading` | A's headings changed | No (`references` edge) |
| A transclusion cycle B → C → A → B | A gained or lost a `::file` | No (B has no edge into A) |
| Schema findings | A is an open schema, types file, or JSON Schema that B's `$schema` reads | No (not a graph edge) |
| A slot or observed property value | B's slot job read A's unsaved text | No |
| Any finding, when A is a trigger or kind file | A's buffer makes a registry stale | No |
| Cross-file sequence findings | A's sequence rows name B | Yes, by the existing `targets` queue |

The test run confirms the non-graph rows are real. With narrowing on,
`schema_slots_editor::unsaved_buffers::markdown` times out: a slot that read
an unsaved Markdown buffer is marked stale by `SlotSnapshots::invalidate_paths`,
but its job is only demanded by a refresh of the document that owns the slot,
and that refresh no longer happens.

DMLS already records every one of these read sets. They are just not
consulted for this purpose:

- graph edges in the live snapshot;
- `CachedSchema::deps`, `probes`, and `searched`, and the YAML contract's
  equivalents;
- each slot entry's `installed.reads`;
- each trigger registry's and host registration's inputs.

Narrowing does not help a watched-file event. With `x` on, one saved file
still costs 168 ms with 20 documents open, because `apply_watched_changes`
refreshes all 20 (21 publishes per save). The same read sets answer "who read
this path" for a disk change.

A cost that narrowing exposes: with one publish per keystroke, time still
grows by 0.3–0.65 ms per open document (50 → 56 ms here; 11 → 24 ms in the
20,000-file corpus). That is the live graph rebuild, which rebuilds the nodes
and references of every parsed document on every edit.

### S6. The server cannot see its own queue

Twenty back-to-back changes take 0.9–1.0 s and produce 20 publishes. The
prototype defers the refresh until the inbox is empty. The first version of
it changed nothing, for a reason the review did not find: `lsp-server`'s
stdio transport hands messages to the dispatch loop through a channel of
capacity zero (`bounded::<Message>(0)` in `stdio.rs`). The reader thread
blocks until the loop takes a message, so the loop's receiver is always
empty. Three things follow:

- No change can be coalesced, because the next one is never visible.
- `$/cancelRequest` can never arrive before the request it cancels has
  finished. `CancelLedger` records ids that are already answered; only
  requests parked on the index build or a registry job are ever cancelled.
- `diagnostics.debounce_ms` could not be honored even if it were read.

With a pump thread that moves messages into an unbounded inbox, the burst
takes 107 ms and produces 2 publishes.

**Does any client need diagnostics for every version?** No. The protocol
makes `version` optional on `publishDiagnostics` and says a publish replaces
the previous one for that URI; a client that tracks versions drops a stale
publish. Nothing in VS Code, Zed, Neovim, or Helix waits for a publish per
version.

**Does anything in this repository?** Yes: the test harness. Ten tests fail
with coalescing on. They send `didChange`, then use a request round trip
(`flush_server`, `round_trip`, `latest`) as proof that the change's
diagnostics are published. With a deferred refresh the response arrives
first. `yaml_document_session::an_unsaved_edit_of_a_json_schema_target_…`
reads an empty diagnostics list for that reason; the six
`schema_slots_editor` and two `workspace_file_list` failures are the same
pattern with slot jobs and parse counts. This is ruling 1.

The prototype keeps request ordering exact. A change only stores its text and
marks the document; the index and schema buffers are brought up to date
before any message other than a change or a cancel is handled, so a request
never sees a text that does not match its positions. Only the diagnostics
refresh waits for the inbox to drain.

### S7. One document version is analyzed once per request

`with_document_over` builds the overlay for every request. Keeping the built
overlay and the provider diagnostics until the next message that can change
server state takes requests from 13–34 ms to 0.3–1.0 ms. The refresh that a
keystroke runs fills the memo, so the five requests after it are nearly free:
the cycle goes from 121 ms to 48 ms.

**What invalidates it.** The overlay reads the buffer text and version, the
configuration, the workspace roots, the document's resolution context, the
trigger registry version, the installed hosts' version, the slot snapshot
generation, every other open buffer (as a schema source), and dependency files
on disk. Every one of those changes on the dispatch thread while it handles a
notification, a worker's result, a timer, or `workspace/executeCommand`.
Requests change none of them, with one exception: a request can parse a
referenced target and swap the graph snapshot, so memoized diagnostics also
key on the snapshot they were computed over. The prototype therefore uses one
counter, bumped by every message that is not a plain request. This is
ruling 2.

**The hover regression is found.** Hover went from 27 to 37 ms and code
action from 14 to 23 ms because commit `cd2c20d6d` made both recompute the
document's diagnostics on every request (to attach the user-event entry).
`git log -S` on those two lines gives only that commit. The memo removes the
cost: hover is 0.4–0.6 ms.

**Three tests fail with the memo on**, none for a behavior reason. Two
logging tests expect `overlay_build_ms` and `schema_assembly_ms` on a hover's
completion line, and a memo hit has no such stage.
`recursive_schema_editor::completion_and_hover_open_only_the_definitions_on_the_cursor_path`
counts definitions opened per request, and a hit opens fewer.

### S8. What a CI check can and cannot catch

The unstaged gap is attributed. With stage timers around each step of a
keystroke:

| Step | 1 open | 20 open |
| --- | --- | --- |
| `index_buffer` (reference extraction and graph rebuild) | 19.1 ms | 28.1 ms |
| Overlay build and providers, all refreshed documents | 29.7 ms | 147.9 ms |
| Registry lookup, target preparation | 0.2 ms | 2.9 ms |
| Publishing | 0.01 ms | 0.7 ms |

Publishing is negligible. The whole gap is `index_buffer`, which has no
request-timing stage.

A wall-clock benchmark is the wrong CI check. Two identical baseline runs on
this host differed by 10% on the burst and by 5% elsewhere, and hosted
runners are noisier. Every regression in the review is a change in how many
times something ran, and DMLS already has the convention for asserting that:
process-wide work counters read before and after (`dmls::work_counters`,
`context_build_count`, `simplified_schema::work_counters`), private to a test
under nextest's process-per-test model.

### S9. A registered host's bundle is prepared twice, and both copies are kept

The frozen Claudine bundle (format 4, 23 members) registered in a two-document
repository, release build, three runs:

| | No registration | Claudine registered |
| --- | --- | --- |
| `didOpen` to first diagnostics | 0.67–0.68 s | 1.79–1.88 s |
| CPU at that point | 0.66–0.68 s | 1.79–1.88 s |
| Resident memory | 230 MB | 562 MB |

So a registered host costs 1.1 s and 332 MB at startup in release, on top of
the review's R1.

In the stack profile of the registry worker, 36% of samples are the load
(`load_entries`) and 64% are `LoadedRegistrations::reprepared` under
`with_legacy_sharing`. `overlay/hosts.rs:336` prepares the whole bundle a
second time, eagerly, to build the projection that hover and completion text
read. Inside either pass the time is trigger payload resolution
(`expand_imports` 46%, `check_declarations` 24%).

The review's test-profile figures (`declared_types` 58%, `prepare_members`
28%) did not reproduce, in release or in the test profile. One
Claudine-hosted test (`claudine_schema_discovery::a_misspelled_long_form_key_…`)
sampled in the worktree's debug test binary of 22:44 gives the same shape as
release: 47% in the load, 53% in `reprepared`, with `declared_types` at 10%
and `prepare_yaml_kind` at 28% (116 samples). That binary was built from a
later tree than the review's, so the review's figure may have been true of
its build; either way the second preparation is the larger half in both
profiles, and decision 5 removes it from the 120 Claudine-hosted tests too.

### S10. Narrowing the context drop is right, but two things lean on the broad one

`RepositoryContexts::invalidate` drops the repository's context for any
changed path under it, so every watched save rebuilds the context and gives
it a new generation. The generation is part of every open document's schema
cache key, so every open document then reassembles its schema. Across the
driver's 31 watched notifications:

| | Context builds | CPU per save, 20 open |
| --- | --- | --- |
| Today | 32 | 370–386 ms |
| Drop only for manifests and `.git` paths | 2 | 185 ms |

The second build in the narrowed run is the `.git/HEAD` event, which should
rebuild.

Two things depend on the broad drop today:

1. **Workspace membership files.** `is_context_input` lists four manifest
   names (`PACKAGE_MANIFEST_FILE_NAMES`). The package catalog a context
   carries comes from `sniff`, which also reads `pnpm-workspace.yaml`,
   `go.work`, `nx.json`, `lerna.json`, `rush.json`, `turbo.json`,
   `project.json`, `pants.toml`, `settings.gradle`, `settings.gradle.kts`,
   `pom.xml`, `WORKSPACE`, `WORKSPACE.bazel`, and `MODULE.bazel`. A change to
   `pnpm-workspace.yaml` rebuilds the context today only because the YAML
   watch glob reports it and every report drops the context. The others are
   not watched at all, which is an existing defect: editing `go.work` leaves
   `^` resolution stale until restart.
2. **Schema reselection.** Two `generation_reads` tests fail with the narrow
   drop (`a_reported_closer_match_moves_validation_and_the_reference_facts_together`
   and its YAML-contract twin). Creating a closer `service.schema.yaml` must
   make the next preparation select it. Today that happens only because the
   event bumps the context generation; with the generation stable, the
   document keeps the farther file. The spike did not find which selection
   memo holds the old choice.

### S11. Build and link time is not a problem

In the scratch copy, debug profile, `mold` linker:

| Step | Wall | CPU |
| --- | --- | --- |
| Cold build of the DMLS test binaries | 2 min 52 s | 16 min |
| One-line change in `dmls/src`, rebuild DMLS tests | 5.6–6.8 s | 7–14 s |
| One-line change in `darkmatter/lib/src`, rebuild DMLS tests | 10–25 s | 12–61 s |
| Same change, rebuild the library's own tests | 35 s | 107 s |
| Run one test with nextest | 1.1 s | |

The 467 MB l1 binary takes 3.2–6.4 s to compile and link together. Linking is
not what makes iteration slow, and no debug-info or binary-split change is
worth making for it. The range on the library rows is host load and a move of
the build directory between runs; the low end had a warm incremental cache.

One real cost showed up. `just test` builds each package with its own feature
set (`effects-instrumentation,work-counters` for the library,
`effects-instrumentation` for DMLS, `test-fixtures` for the CLI), so
`darkmatter` is compiled once per feature set: 14 s for the library's tests
and 16 s again for DMLS's after the same one-line change. That is also why
`target/debug` holds dozens of `libdarkmatter` rlibs.

The CLI's test binaries were not timed.

### S12. Scale

The driver on the synthetic corpora, release build:

| | `large-20k` | `dense-5k` |
| --- | --- | --- |
| Workspace walk | 94 ms | 23 ms |
| Keystroke, 1 open | 10 ms | 7 ms |
| Keystroke, 20 open | 63 ms | 76 ms |
| Keystroke, 20 open, prototype | 24 ms | not run |
| Cold index build (wall / CPU) | 2.2 s / 19.8 s | 1.2 s / 10.8 s |
| `workspace/symbol`, warm | 131 ms | 39 ms |
| `references`, warm | 23–28 ms | 13–14 ms |
| Resident memory after the index build | 408 MB | 361 MB |

Nothing here is alarming at 20,000 files. The walk is negligible. Warm
`workspace/symbol` is the one request that scales with the file list (131 ms
at 20,000, 86 ms at this repository's 7,168) and is the only one above 100 ms.
The per-open-document keystroke cost is the same refresh-all found in S5.

These corpora have no HTML, no schemas, and notes of about 4 KB, so they say
nothing about the review's R1–R3.

## Decisions

### 1. Refresh what an edit or a disk change can affect, from the read sets DMLS already keeps

For a changed path (an edited buffer or a watched file), the documents to
refresh are:

- the document itself, when it is open;
- every open document with a `references`, `includes`, `transcludes`,
  `uses_file`, or `uses_schema` edge to the changed document's root or any of
  its headings, in the snapshot before or after the change (before, for a
  link the edit breaks; after, for one it repairs);
- every open document in the same transclusion component as the changed
  document, following `transcludes` edges in both directions, so every member
  of a cycle is refreshed;
- every open document whose cached schema, standalone resolution, or YAML
  contract lists the path in its dependencies, probes, or searched locations;
- every open document that owns a slot snapshot whose reads include the path;
- every open document, when the path is an input of any trigger registry,
  kind registry, or host registration. This is the existing behavior and is
  rare.

Events that have no single path keep refreshing every open document: a
configuration change, an installed file list, a registry or host install, a
context drop, `executeCommand`.

The rule is one function that takes a path and returns the open documents to
refresh, used by `didChange`, `didOpen`, `didClose`, and
`didChangeWatchedFiles`. It must not be a second copy of what each cache
already knows: each cache answers "did you read this path" for itself.

The live graph rebuild per edit (0.3–0.65 ms per parsed document) is left as
it is. It is a quarter of a keystroke at 20 open documents after this change
and is worth its own measurement once part 1's reference-extraction fix
lands.

### 2. The dispatch loop reads ahead

DMLS owns an unbounded inbox in front of the dispatch loop, filled from the
transport's receiver, so the loop can see what is queued. With it:

- A `didChange` stores the text and marks the document. Before any message
  other than `didChange` or `$/cancelRequest` is handled, the marked
  documents' buffers are indexed, so every request runs against the text its
  positions refer to.
- A request whose `$/cancelRequest` is already in the inbox is answered
  `RequestCancelled` without running.
- `handle_shutdown` reads the same inbox, so `exit` is still seen.

The deferred diagnostics refresh runs when the inbox is empty (ruling 1,
decided). A request is answered against current text without waiting for it.

A response therefore no longer proves that an earlier change's diagnostics
were published. The test harness gets an idle barrier: the server reports on
the existing startup observer channel when it has refreshed with an empty
inbox, and `flush_server`, `round_trip`, and the helpers built on them wait
for that report. Tests keep calling the same helpers.

`diagnostics.debounce_ms` stays unread. Draining the inbox gives the effect a
debounce was meant to give without adding latency to a single keystroke. The
key is removed from the configuration, its schema, and its documentation.

### 3. One analysis per document per server state

The built overlay and the provider diagnostics for an open document are kept
and reused until the server's state can have changed. Hover and code action
read the kept diagnostics. The refresh a change triggers fills the entry, so
the requests that follow a keystroke reuse it.

The state is one counter, bumped by every message that is not a plain
request: a notification, a worker's result, a timer, and
`workspace/executeCommand` (ruling 2, decided). An entry is valid while the
counter is unchanged. Also:

- a memo hit records no `OverlayBuild` or `SchemaAssembly` stage, and the
  request log line omits them, as it does for any stage that did not run;
- kept diagnostics are keyed on the graph snapshot they were computed over;
- `OverlayState::forget` drops the entry when the document closes.

### 4. A context is dropped only by what feeds it

`RepositoryContexts::invalidate` drops entries only for a context input. The
set of context inputs becomes the full set of files the package catalog
reads, exported by `sniff` as one list beside `PACKAGE_MANIFEST_FILE_NAMES`,
and used by `is_context_input`, the context-input watch globs, and
`scan_manifests`. This also fixes the unwatched `go.work`, `nx.json`, and
similar files.

Schema reselection gets its own invalidation: a created or deleted file at a
location a selection probed makes that selection stale, without a context
rebuild. The implementation first finds which memo the two `generation_reads`
tests show holding the old selection; those tests pass unchanged.

### 5. A host's hover projection is not prepared before it is needed

`overlay/hosts.rs` stops calling `reprepared` on the load path. First
diagnostics for a registered host's document no longer wait for it. The
projection is prepared by a second worker job queued once the load is
installed, and installed when ready (ruling 3, decided). Until then hover and
completion text read the unprojected host; installing the projection bumps
the state counter of decision 3, so the next hover shows the projected text.

Caching a prepared bundle on disk by content hash, which the review asked
about, is not part of this spec. Removing the eager second preparation takes
about 64% of the worker's time at no risk; a disk cache adds a persisted
format that has to be versioned and invalidated. Measure again after this
change before deciding it is needed.

### 6. Regressions are caught by counting work, not by timing it

One L1 session test opens a frozen lifecycle document and a second, unrelated
document, then asserts counter deltas:

| Action | Assertion |
| --- | --- |
| Open the first document | The embedded user-event catalog is not prepared (part 1's guard, kept here so the two land in one test) |
| One body edit | 1 overlay build, 1 publish, 0 context builds, 0 schema assemblies for the unrelated document |
| Five requests after the edit | 0 overlay builds, 0 diagnostics computations |
| 20 changes with no reads between them | At most 2 refreshes |
| A watched-file event for an unrelated Markdown file | 0 context builds, 0 overlay builds |

New counters: overlay builds, provider-diagnostics computations, refreshes,
and publishes, in `dmls::work_counters`.

`index_buffer` gets a request-timing stage (`index_ms`), so the slow-request
log accounts for the whole of a `didChange`.

The latency driver stays a manual tool. `dmls --bench-session` is not built:
the counters catch the regressions, and the driver already measures latency
when someone needs a number.

### 7. One feature set for the area's test build

`just test` and `just test-slice` build `darkmatter`, `darkmatter-cli`, and
`darkmatter-lsp` with one unified feature set
(`effects-instrumentation,work-counters,test-fixtures`, each where the
package declares it), so `darkmatter` compiles once per edit. If a package's
tests depend on a feature being off, that is found by this change and fixed
in the test.

## Rulings

All three were decided by the author on 2026-12-04. The options are kept as
the record of what was weighed.

### Ruling 1. When does a deferred diagnostics refresh run?

**Decided 2026-12-04: option A.**

**Context.** With the inbox, a `didChange` no longer has to refresh
immediately. The refresh has to run at some point after it. Today a response
to any request sent after a `didChange` is proof the change's diagnostics
were published, and the DMLS tests use that as their barrier at 168 call
sites (`flush_server`, `round_trip`, and helpers built on them). Ten tests fail in the prototype
because it breaks that.

| Option | What it does | Example: `change, change, hover, change` then idle | Cost |
| --- | --- | --- | --- |
| **A. When the inbox is empty (recommended)** | Refresh once nothing is queued. Requests are answered against current text without waiting for a refresh. | 1 refresh, after the last change | The test barrier must change: a harness call that waits for the server to report it is idle (the existing startup observer channel can carry the event). Ten tests fail until it does; the rest pick it up from the harness. |
| B. Before any request | Refresh before answering any request; only consecutive changes coalesce. | 2 refreshes (before the hover, and at idle) | No test changes. Little gain in a real editor, which sends requests between keystrokes: the 20-change burst still collapses, ordinary typing does not. |
| C. After a fixed delay | Refresh `debounce_ms` after the last change. | 1 refresh, delayed | Adds latency to every single keystroke and makes tests time-dependent. |

A is recommended because requests between keystrokes are the normal case, and
B gives up the gain exactly there.

### Ruling 2. How is the per-document memo invalidated?

**Decided 2026-12-04: option A.**

**Context.** The memo is correct only while nothing it read has changed.

| Option | What it does | Example | Cost |
| --- | --- | --- | --- |
| **A. One state counter (recommended)** | Every message that is not a plain request bumps a counter; an entry is valid while the counter is unchanged. | Hover, tokens, and symbols after one keystroke share one build. Any notification, worker result, or timer discards every entry. | About 30 lines. Simple to argue correct. An entry never survives a keystroke in another document, so it does not make refreshing an unchanged document cheap; decision 1 does that by not refreshing it. |
| B. A key per input | Key each entry on the text, context generation, registry, host, and slot versions, and dependency hashes. | An entry survives events that do not touch its inputs. | This is what `CachedSchema` already attempts, and a hit there still costs 13 ms today because the hit path re-reads and re-hashes dependency files and rebuilds the authoring state. Every new overlay input needs a new key part, and a missed one is a stale-diagnostics bug. |

One consequence of A to accept: a client with no file watcher, where today
each overlay build re-hashes dependency files, sees a schema file changed by
another program at the next message that is not a plain request (any
keystroke or save) instead of at the next request.

### Ruling 3. When is a host's hover projection prepared?

**Decided 2026-12-04: option A.**

**Context.** The projection is a second full preparation of the bundle
(about 0.7 s and an unmeasured share of 332 MB for Claudine). Only hover and
completion text read it.

| Option | What it does | Cost |
| --- | --- | --- |
| **A. In a second worker job, after the load is installed (recommended)** | Diagnostics appear after the first preparation. The projection is installed when ready; a hover before then shows the unprojected text. | The same total CPU and memory, off the path to first diagnostics. A hover in the first second can show a slightly different rendering of a shared type. |
| B. On the first hover or completion that needs it | Never prepared for a session that does not hover. | That first hover blocks the dispatch thread for about 0.7 s, or has to park like a registry wait. |
| C. Keep it eager | No change. | First diagnostics stay 1.1 s later than without a host. |

## Requirements

1. An edit to a document refreshes that document and exactly the open
   documents decision 1 names. With 20 unrelated documents open, one body
   edit produces one `publishDiagnostics`.
2. Each row of the S5 table has a test that edits A and observes B's
   diagnostics change: anchor link, three-document transclusion cycle, open
   schema source, slot read of an unsaved buffer, trigger file, sequence
   target.
3. A watched-file event for a path no open document read produces no
   publish.
4. Twenty `didChange` notifications sent with nothing between them produce at
   most two refreshes, and the last published version is the last sent. A
   request queued between changes does not cause a refresh.
5. A request between two queued changes is answered against the text of the
   change before it.
6. A request whose cancellation is queued behind it is answered
   `RequestCancelled` and runs no provider.
7. Between two state-changing messages, any number of requests for one
   document build its overlay at most once and compute its diagnostics at
   most once.
8. A watched change to a file that is not a context input builds no context.
   A change to any file the package catalog reads rebuilds it, including
   `pnpm-workspace.yaml` and `go.work`.
9. The two `generation_reads` closer-match tests pass unchanged.
10. With a host registered, first diagnostics are published without waiting
    for the hover projection, and the projection is prepared off the dispatch
    thread. A hover after it is installed shows the projected text.
11. The counter test in decision 6 exists and fails when any of requirements
    1, 3, 4, 7, or 8 regresses.
12. `docs/lsp/` pages that describe the refresh, the request log stages, and
    `diagnostics.debounce_ms` are corrected in the same change (the key is
    also removed from `docs/use-skills/use-dmls/configuration.md`), and
    `.claude/skills/darkmatter/dmls.md` records the inbox, the affected-set
    rule, and the memo.

## Expected results

Measured with `measure/latency-driver.py` on the same scenario, before part 1
lands:

| Scenario | Today | Target |
| --- | --- | --- |
| Keystroke, 20 open | 187 ms | under 65 ms |
| Keystroke plus 5 requests, 20 open | 270 ms | under 70 ms |
| 20-change burst | 0.9–1.0 s | under 150 ms |
| Hover | 34 ms | under 2 ms |
| Saved unrelated file, 20 open, CPU | 370–386 ms | under 20 ms |
| Claudine host, `didOpen` to first diagnostics | 1.8 s | under 1.2 s |

The saved-file and host targets are estimates. The prototype covered neither
the narrowed refresh for watched events nor the deferred projection.

## Tests

- The counter session test of decision 6.
- One test per row of the S5 table (requirement 2).
- Router tests for the inbox: ordering of a request between changes, a
  queued cancel, shutdown and `exit` through the inbox.
- The memo: a state-changing message between two hovers rebuilds; a hover
  that parses a new target does not reuse diagnostics from the older
  snapshot.
- Context inputs: one test per file name in the exported list that a change
  to it rebuilds the context, and one that a Markdown save does not.
- The two logging tests and the `recursive_schema_editor` count test are
  updated to the memo's behavior, with a second request in each asserting the
  hit.
- The existing 2,433 passing DMLS tests pass.

## Non-goals

- The review's R1, R2, R3 and heap attribution (spikes S1–S4).
- Incremental text sync. Full sync costs a string copy per change, which is
  not where the time goes.
- An incremental live graph rebuild.
- Making `workspace/symbol` sublinear in the file list.
- A disk cache of prepared host bundles.
- `dmls --bench-session` or any wall-clock check in CI.
- Debug-info, linker, or test-binary-split changes.

## Files

- `measure/spike-router.diff`: the prototype, against `a27d291b2`. Reference
  only; it uses thread-local state and an environment switch and is not to be
  merged.
- `measure/latency-driver.py`: the driver used for every latency figure here.
