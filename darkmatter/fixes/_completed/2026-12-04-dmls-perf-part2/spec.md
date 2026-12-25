---
kind: fix
created: 2026-12-04
status: finalized-spec
area: darkmatter
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-04
review-iterations: 2
implemented: true
implemented-by: claude/opus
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
ready: true
human-review: false
---

# DMLS performance, part 2: do each piece of editor work once

## Why this exists

The [DMLS performance review](/darkmatter/reviews/2026-12-04-dmls-perf/review.md)
measured how Darkmatter's language server spends time while an editor is
open. This fix covers repeated diagnostics, request analysis, repository
discovery, and registered host preparation. The embedded user-event
catalog, HTML reference extraction, repeated schema cloning, and heap
analysis belong to `2026-12-04-dmls-hot-paths`, called part 1 below.

DMLS repeats work whose inputs have not changed. With 20 documents open,
one keystroke followed by five editor requests cost 270 ms of server CPU
time. The prototype brought that to 59 ms using the changes measured here.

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

The prototype exposed 16 failures in the 2,435-test run. The design below
accounts for the affected editor behavior and the tests' assumptions about
when diagnostics are published.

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

**Limits.** Measurements came from one loaded Linux host (load average
9–24), and nothing was measured on macOS or Windows. The tables use process CPU time where it differed from elapsed time,
unless both are labeled. The baseline includes costs addressed by part 1,
so both the absolute times and the speedup ratios can change when that work
lands.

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
| Schema findings from a registry | An unsaved YAML kind definition can stale its registry. A Markdown trigger's saved bytes can stale its registry. | No |
| Cross-file sequence findings | A's sequence rows name B | Yes, by the existing `targets` queue |

The test run confirms the non-graph rows are real. With narrowing on,
`schema_slots_editor::unsaved_buffers::markdown` times out: a slot that read
an unsaved Markdown buffer is marked stale by `SlotSnapshots::invalidate_paths`,
but its job is only demanded by a refresh of the document that owns the slot,
and that refresh no longer happens.

DMLS already keeps graph edges, the files and candidate locations consulted
during schema preparation, completed slot reads, and the inputs to
registries and host registrations. These records can identify much of the
affected set. A newly satisfiable link or a worker result whose full read
set is still unknown needs the handling described under Decisions.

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
  finished if its provider runs synchronously. Requests parked on the
  index build or a registry job can already be canceled.
- A diagnostics refresh driven by an empty queue sees little of a burst
  with this transport.

With a pump thread that moves messages into an unbounded inbox, the burst
takes 107 ms and produces 2 publishes.

Each `publishDiagnostics` notification replaces the previous list for its
document. DMLS supplies the version it analyzed for open buffers, so
clients that track versions can identify stale results. Coalescing can
skip intermediate versions while still publishing the latest diagnostics,
including an empty list when findings clear.

**The test harness does depend on a publish per change.** Ten tests fail
with coalescing on. They send `didChange`, then use a request round trip
(`flush_server`, `round_trip`, `latest`) as proof that the change's
diagnostics are published. With a deferred refresh the response arrives
first. `yaml_document_session::an_unsaved_edit_of_a_json_schema_target_…`
reads an empty diagnostics list for that reason. The
`schema_slots_editor` and `workspace_file_list` failures show the same
pattern with slot jobs and parse counts. The author chose to update the
test barrier and defer publication until the queue drains.

The prototype keeps request ordering exact. A change only stores its text and
marks the document. The index and schema buffers are brought up to date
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
trigger registry version, the installed hosts' version, slot snapshots,
other buffers used as schema sources, and files on disk. A notification,
worker result, timer, or command can change the server's view of these
inputs. A request can parse a referenced target and change the graph, and a
worker can install a registry before the router processes its completion
message. The reuse rule below accounts for both cases and records the
freshness trade-off for disk changes the server has yet to observe.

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
later tree than the review's. In both profiles, the second preparation
accounted for more than half the sampled work. Deferring it shortens the
path to first diagnostics. The server still does the work for each
installed revision that needs the projection.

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
   watch glob reports it and every report drops the context. Several other
   inputs have no matching context watch or save-time manifest check. For
   example, an edit to `go.work` can leave `^` (package-root) resolution
   stale.
2. **Schema reselection.** Two `generation_reads` tests fail with the narrow
   drop (`a_reported_closer_match_moves_validation_and_the_reference_facts_together`
   and its YAML-contract twin). Creating a closer `service.schema.yaml` must
   make the next preparation select it. Today that happens only because the
   event bumps the context generation. With the generation stable, the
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
the build directory between runs. The low end had a warm incremental cache.

Separate package invocations in the scratch copy selected different library
features. After the same edit, the library compiled in 14 s for its own
tests and again in 16 s for the DMLS tests. The CLI test binaries were
outside this measurement.

> **Review note.** The current [Darkmatter test recipe](/darkmatter/justfile)
> already passes all local Level 1 packages to one Nextest invocation
> through the [shared test runner](/just/devops.just). A local
> `just test-slice` narrows that same build. The separate-invocation figures
> therefore describe the scratch measurements. CI runs packages separately
> to preserve per-package reports and completion records. This fix needs
> no test-runner change or further build-time spike.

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

These corpora use notes of about 4 KB without HTML or schemas. They measure
scaling with the number of files and open documents.

## Decisions

### Refresh the open documents a change can affect

Use one affected-document rule for open, change, close, and watched-file
notifications. Capture the affected documents from the old and new graph
and dependency records, including records about to be cleared, then
deduplicate the result across all paths in the batch. Refresh the open
documents in these cases.

- The edited or newly opened document, including an untitled buffer with no
  file path. A close cancels pending work for that open instance and
  publishes the closed-file diagnostics, retaining any applicable registry
  or registration warning. Reopening the same URI starts a new instance.
- Owners of links or other file references whose resolution, heading,
  ambiguity, or source changed. Inspect the old and new resolution, including
  an unresolved reference that a new file or heading can satisfy and an
  already resolved wiki link that becomes ambiguous when a second matching
  file is created. A walk over incoming edges alone misses these cases.
- Transitive includers of changed content and members of a transclusion
  cycle that appeared or disappeared. Follow incoming transclusion edges
  through both graph snapshots and include members of a cycle whose
  membership or diagnostic changed. A sibling include that shares a target
  with the edited document needs a refresh only if its own inputs changed.
- Owners of a Markdown schema, standalone schema, or whole-YAML contract
  that read the path or searched for a candidate there. Include candidates
  that were absent and directory changes that affect a recorded search.
  Each cache decides whether its own inputs changed using the same rule for
  refresh selection and invalidation. Incomplete dependency records use
  the existing conservative retry for the affected scope, including failed
  YAML contracts whose preparation may have missed a dependency.
- Owners of affected schema slot or observed property reads. Include an
  in-flight result whose reads turn out to have changed. Reject the
  outdated result and refresh its still-open owner so it requests new
  work. Preserve explicit permission checks and the existing slot worker.
- Recipients of cross-file sequence findings whose owner changed or closed,
  including previous recipients that need a finding cleared. Preserve
  the existing sequence findings queue in
  [the DMLS router](/darkmatter/dmls/src/router.rs) and its follow-up
  refreshes when an owner's findings settle. Deduplicate pending recipients
  and revisit one if its findings change after it was processed.

Use the existing source rules. Ordinary references, schema sources that
support unsaved text, and slot reads use the open buffer when one is
available. A disk event still updates disk facts and inputs that are read
from disk. Unsaved Markdown trigger and host files do not replace their
saved registry inputs. Unsaved YAML kind definitions can affect the kind
registry. Preserve registry and host install notifications, warnings and
clears for closed registry files, and the existing save-time rescan for
clients without reliable watches.

Refresh all open documents when the change invalidates inputs shared
across the workspace, such as effective configuration, a startup file
list, a repository context drop, a registry or host install that changes
validation, or an existing command that invalidates all analysis. When a
graph change cannot be narrowed from recorded facts, use the existing
refresh for the affected workspace. An ordinary unrelated file edit or
watched update must still avoid that fallback.

Keep the existing graph rebuild. The measurements already show its cost
relative to the work this fix removes.

### Read ahead while preserving message order

Give the dispatch loop an inbox fed from the transport so it can see
messages already received by the server. Bound read-ahead and let the
transport wait when the inbox is full. Full-document updates can be large,
and the transport currently limits how many accumulate while a provider
is busy. Coalesce text only after admitting messages in order.

- Apply each valid full-text change to the open document and retain the
  newest text to index for that document. Before dispatching any message
  that reads or changes document state, including a worker result or
  timer, bring the index and schema buffers up to date with the preceding
  edits. In `change(v2), hover, change(v3)`, an immediate hover sees
  version 2. Preserve the existing cancellation and readiness checks when
  a parked request resumes. A parked request resumes against the current
  state, as it does today. Seeing a later change in the inbox alone never invalidates a
  request.
- Check for cancellation already visible in the admitted inbox before
  starting the request or its prerequisites. A cancellation that arrives
  while a request is parked can also be seen before it resumes. Answer once with the
  protocol's `RequestCancelled` error. Use the existing cancellation path
  for parked requests and consume each cancellation once, so a later
  request does not inherit it. This change does not interrupt a synchronous
  provider already running.
- Keep pending diagnostics by document and publish the current version
  when the inbox drains. Process ready worker results and timers against
  committed buffer state. Diagnostic refresh must still submit slot jobs
  and synchronize watches it discovers. The author decision below covers
  the normal idle case, and a queue that stays busy is bounded by the
  500 ms maximum wait.
- Keep shutdown, `exit`, and disconnect on the same input path. Preserve
  the existing answers to parked requests on shutdown, suppress pending
  open-buffer publications once shutdown begins, and stop and join any
  added inbox worker on exit or disconnect. Exercise this through stdio
  as well as the in-process router.

A request response now proves the request ran, and diagnostics may still
be pending. Give [the DMLS session fixture](/darkmatter/dmls/tests/common/mod.rs)
an explicit, correlated barrier on its existing observer channel.
Acknowledge a fixture's barrier after processing its preceding input,
publishing the pending diagnostics that can run, and submitting any
resulting worker work. A previous idle event cannot satisfy a later
barrier. Keep `round_trip` independent of parked jobs.
`flush_server` and `flush_server_with` still wait for registry jobs and
buffer their publications. Tests holding a worker gate keep their present
wait boundaries. A test that checks parse counts can use the barrier
without triggering a workspace-symbol index build.

Remove `diagnostics.debounce_ms` from supported configuration, its schema,
and examples, since DMLS has never used it to schedule publications.
Old editor settings and `.dmls.toml` files carrying the key must still
load their other settings. Treat the retired key as ignored, including
where a value has the wrong type, and verify that adjacent settings and
unrelated configuration errors still behave as documented. Host registration
reloads keep their separate settle window.

### Reuse a document analysis while its inputs are current

Keep the built overlay and provider diagnostics for each open instance.
Refresh and requests share the same entry. Hover and code action reuse
the provider findings, while publication still applies the current graph,
registration warnings, listing rules, and cross-file sequence findings.

Use the author-approved server state counter. Advance it before using
state changed by a notification, worker result, timer, or
`workspace/executeCommand`, including changes applied just before a
request. A worker can currently update shared registry state before it
sends a completion event. A cache hit must also agree with the installed
registry, host, and YAML generations if they can advance ahead of that
event. Consult existing installed versions without re-reading the sources.
Use the exact graph snapshot for graph-sensitive diagnostics, including a
request that parses a target. Reuse graph-independent overlay work where
its inputs are still current. Clear the entry on close.

A cache hit omits the overlay build and schema assembly stages from the
request log. A parked request still checks cancellation, registry
readiness, and freshness before using a cached entry.

### Rebuild a repository context only when a discovery input changes

The [DMLS repository context](/darkmatter/dmls/src/context.rs) supplies
file-resolution roots and package membership. Keep its generation stable
across ordinary document and schema changes. Have Sniff own the set of
package discovery inputs that can change those roots or membership,
including inputs that can appear after discovery. Use the same source for
classification, watcher patterns, and the server-rescan comparison.
`pnpm-workspace.yaml` and `go.work` are concrete cases. Check the inputs
of the package catalog actually used by DMLS, including applicable
project markers such as Bazel build files. Derive coverage from the
repository context being rebuilt. For example, an editor opened in a
Go module subdirectory can still depend on a `go.work` file in the
repository root. Scope any new watches and rescan checks to these
discovery inputs and use Sniff's discovery rules for which locations
count. Keep package-manifest identity
separate for existing Sniff callers that enumerate manifests. A workspace
input that can also be edited as a YAML document keeps its editor
behavior.

Keep the existing invalidation for reported Git metadata changes and
repository boundaries, including a `.git` file used by a worktree.
Preserve the existing per-scope handling for Git inputs. Use the repo's
path identity and resolution rules for comparing watcher paths, buffer
paths, and recorded inputs, including across aliases and on Windows.

A schema selection can change while its repository context is still
valid. Invalidate the cached selection on a reported change to a file or
search location it depends on, including the appearance of a nearer
candidate or removal of the selected one. Use one preparation for
validation and its hover, definition, and link facts. Keep the existing
closer-match tests in
[the DMLS generation tests](/darkmatter/dmls/tests/l1/generation_reads.rs)
and verify the context generation stays stable.

### Install the host's editor presentation after its validation view

Install the verified host registration first, so diagnostics can use it as
soon as validation and its existing prerequisites are ready. Queue the
hover and completion presentation as a second job over the same verified
bundle snapshot. Give registry preparation that requests or startup
diagnostics are waiting on priority over queued presentation work.
Presentation is never a prerequisite for a request or a diagnostic
publish. A presentation already running can occupy the worker until it
finishes. Before the job finishes, hover
and completion use the ordinary view of that same installed release.

Install a result only for the scope and verified revision that requested
it. Discard a superseded result and reuse a ready presentation for a
matching revision and context. Keep one pending presentation per scope.
Installing presentation changes the editor view only. Invalidate every
cached host view that can still carry the fallback, including Markdown
schema and frontmatter-less views and whole-YAML views that use it.
Bumping the outer state counter alone leaves those inner views stale.
The next hover or completion reads the new presentation without
reassembling validation schemas, re-running diagnostics, or reloading the
bundle. If the projection cannot be prepared, retain the ordinary view.

> **Review note.** The measured 64% is the second preparation's share of the
> worker profile. Moving it off the path to first diagnostics does not
> eliminate that CPU work or establish a memory saving.

### Verify the amount of work with counters

Use the existing Level 1 session fixture and per-process work counters,
with frozen inputs and a settled registry. The counter test for the
embedded user-event catalog belongs to part 1 and can be reused if it
lands first. Add counters for overlay builds, provider diagnostics runs,
diagnostics refresh batches, and publishes in
[the DMLS work counters](/darkmatter/dmls/src/work_counters.rs).

| Action | Assertion after the matching barrier |
| --- | --- |
| One body edit with an unrelated document open | One overlay build and one publish for the edited document, no context rebuild or unrelated schema assembly |
| Five ordinary requests in the resulting state | No further overlay builds or provider diagnostics runs |
| 20 changes staged together before dispatch | At most two refreshes, with the final document version published |
| An unrelated Markdown update reported by the watcher | No context builds, overlay builds, or diagnostics publishes |

Attribute indexing time to the work that actually performs it. Add an
`index_ms` stage to the request log when indexing runs in that message's
path. If indexing runs in a deferred batch, log that batch's indexing
time separately so one edit's work is counted once.

## Rulings

The author made these decisions on 2026-12-04.

### When does a deferred diagnostics refresh run during ordinary editing?

**Decided: refresh when the inbox is empty.** For
`change, change, hover, change` already queued, the hover gets the text
that preceded it and diagnostics publish after the final change. Refreshing
before hover would split the work into two passes. A fixed delay after
every change would also delay an isolated keystroke. The test fixture
needs an explicit publication barrier because a request can now respond
first.

### When can an open document's analysis be reused?

**Decided: use one state counter.** Hover, tokens, and symbols can share
the analysis built after an edit. The next state change invalidates it.
This avoids rebuilding a complete set of per-input cache keys or rereading
dependency files on each request. The agreed trade-off for a client
without reliable watches is that an unreported external schema edit can
remain invisible to repeated requests until the next invalidating event,
such as a keystroke or save.

### When does the server prepare a host's hover view?

**Decided: queue a second worker job after installing the validation view.**
The first diagnostic result can arrive while presentation is still
preparing. Early hover and completion can show the ordinary rendering of
a shared type until the second job finishes. Preparing only on the first
hover could make that hover wait for the work. Keeping both preparations
ahead of first diagnostics would leave the startup delay in place.

### Do pending diagnostics have a maximum wait while messages keep arriving?

**Decided: yes, 500 ms.** If the inbox never empties (a held key in a
large document, a long multi-cursor edit, a tool rewriting files during
typing), the editor would keep showing warnings from an old version. When
the oldest pending refresh has waited 500 ms, DMLS refreshes at the next
dispatch boundary with the newest committed buffers, then returns to
refreshing at idle. The limit governs when ready refresh work starts. It
is still subject to a running provider and outstanding schema
preparation, and the refresh can delay a queued request by its own
duration. Refreshing at idle only would leave the wait unbounded.
Refreshing after a fixed count of messages gives no predictable wait
because message costs vary. The figure is a judgment: longer than the
measured 20-change burst (about 100 ms), short enough that warnings do
not look stuck. Keep it as one constant.

### Which document version does a request use after waiting for background work?

**Decided: keep the current behavior.** A request that can run
immediately uses the buffer as it stood when the server reached it. A
request parked on the workspace index or a schema registry resumes
against the current state unless the editor canceled it. For example, a
hover at line 12 of version 2 that waits for a registry while version 3
adds a paragraph above runs at line 12 of version 3. Read-ahead makes
this rarer, because a cancellation is seen before the request resumes.
Retaining each parked request's text and matching graph and schema
inputs would add memory and background work that grow with the number of
parked requests, in a fix meant to remove work. The
[protocol's guidance](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#implementationConsiderations)
is to keep such a request running and let the editor cancel a result it
can no longer use.

## Requirements

1. An edit refreshes its own document and every open document it can
   affect according to the recorded graph and dependencies. One body
   edit with otherwise unrelated documents open produces one
   `publishDiagnostics` once the session is settled.
2. Open, edit, close, and watch events preserve diagnostic updates and
   clears for links, transclusion cycles, referenced schemas, slot reads,
   registry inputs, and cross-file sequence findings. A watched update
   to an unrelated file produces no open-document publish.
3. Queued changes coalesce under the approved refresh policy and publish
   the latest processed version at idle, or once the oldest pending
   refresh has waited 500 ms while messages keep arriving. A request between edits can
   read the preceding text without forcing a diagnostics refresh.
   A request that waits for a background prerequisite resumes against
   the current state unless canceled.
4. A request with a cancellation already visible in the inbox returns
   `RequestCancelled` without starting a provider or waiting on an index
   or registry. Preserve shutdown and exit behavior.
5. Requests in one server state reuse a document's overlay and provider
   diagnostics while their input versions and graph still match. Changes
   to the graph, the document's open instance, or installed inputs
   invalidate the relevant entries.
6. A watched ordinary document or schema update leaves the repository
   context generation unchanged. A change to an input that can alter
   package membership or resolution roots invalidates the affected
   context. Closer-schema selection and its reference facts still update
   together.
7. First diagnostics can publish while host presentation is held. After
   its install, hover and completion show the prepared view of the
   current revision. A late result for a superseded revision has no
   effect.
8. Remove the ineffective debounce setting from supported configuration
   and its documentation. Old settings containing the key still load.
   Update the [editor guide](/darkmatter/docs/lsp/), the
   [provider diagnostics reference](/darkmatter/dmls/docs/diagnostics.md),
   the [caller skill](/darkmatter/docs/use-skills/use-dmls/configuration.md),
   and the [repo skill](/.claude/skills/darkmatter/dmls.md) when the behavior
   lands. Publish the updated caller skill through the Darkmatter recipe.

## Expected results

These estimates use the same Linux driver scenario before part 1. The
prototype and baseline measurements above already establish the
performance opportunity.

| Scenario | Baseline | Expected result |
| --- | --- | --- |
| Keystroke, 20 open | 187 ms | under 65 ms |
| Keystroke plus 5 requests, 20 open | 270 ms | under 70 ms |
| 20-change burst | 0.9–1.0 s | under 150 ms |
| Hover | 34 ms | under 2 ms |
| Saved unrelated file, 20 open, CPU | 370–386 ms | under 20 ms |
| Claudine host, `didOpen` to first diagnostics | 1.8 s | under 1.2 s |

The watched-file and host rows estimate changes the prototype did not
exercise. If a timing check is needed to investigate a surprise during
implementation, use a quick sample on one host with
[the existing driver](./measure/latency-driver.py). The figures guide
manual investigation. Acceptance uses the work counters.

## Tests

Use the existing Level 1 fixture, worker gates, and manual clock. Define
the order of messages and wait for publication or worker events directly.
Run focused cases with `just test-slice` from Darkmatter, then the
canonical suite for the affected packages.

- Cover a broken and restored heading, the appearance of a second
  candidate for a wiki link, transitive inclusion and a transclusion cycle
  that clears, an unsaved schema edit and close, an unsaved slot read, a
  saved Markdown trigger, an unsaved YAML kind definition, and a sequence
  finding cleared by its owner's edit or close.
- Stage the burst, request ordering, and cancel-before-dispatch cases in
  the inbox. Exercise a parked request whose document changes before it
  resumes (it runs against the current text), stale idle events, close and
  reopen during pending diagnostics, and shutdown and disconnect through
  stdio. Cover the 500 ms maximum wait in a separate deterministic case
  on the manual clock: a stream that never idles publishes once the limit
  passes, and a burst shorter than the limit publishes once at idle.
- Check the work counters after the matching barrier. Exercise a graph
  change during a request and an installed worker result visible before
  its completion message. Update the existing log and recursive-schema
  tests to distinguish fresh analysis from reuse.
- Keep the two closer-match tests and cover removal of the winning
  candidate with a stable context. Verify that the watch and rescan paths
  share Sniff's discovery inputs, and exercise real membership changes
  with `pnpm-workspace.yaml` and `go.work` in representative fixtures.
- Hold host presentation work until first diagnostics and one fallback
  hover have arrived. Release it and check for projected hover and
  completion text without a diagnostics republish. Supersede a held
  result with a newer registered release and verify that the older
  presentation cannot overwrite it.
- Load old TOML and editor settings with `diagnostics.debounce_ms` and
  another valid setting. Verify the other setting still takes effect, and
  keep the configuration-error tests using a still-supported setting.

## Non-goals

- Embedded user-event catalog, HTML reference extraction, schema-cloning
  fixes, and heap attribution.
- Incremental text sync or an incremental live graph.
- A faster workspace-symbol search or a disk cache of prepared host
  bundles.
- Changes to the test build, debug info, linker, or test binary layout.
- A session benchmark command or wall-clock checks in CI.

## Files

[Prototype diff](./measure/spike-router.diff) records the experimental
changes against commit `a27d291b2`. The design above replaces the
prototype's thread-local state and environment switch.
[Latency driver](./measure/latency-driver.py) reproduces the measured
editor scenario.