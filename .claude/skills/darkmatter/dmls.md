# DMLS

DMLS is Darkmatter's language server. Use this reference for protocol,
workspace, completion, hover, and diagnostic work.

## Contents

- [Architecture](#architecture)
- [Passive-analysis contract](#passive-analysis-contract)
- [File-resolution contexts](#file-resolution-contexts)
- [Features](#features)
- [Schema slots](#schema-slots)
- [Whole YAML documents](#whole-yaml-documents)
- [Registered Markdown data kinds](#registered-markdown-data-kinds)
- [Undeclared properties and unknown functions](#undeclared-properties-and-unknown-functions)
- [Call diagnostics](#call-diagnostics)
- [Rollout chronology](#rollout-chronology)
- [Verification](#verification)

## Architecture

The package area has two editor-facing crates:

- `dmls`: the Language Server Protocol server and workspace/document state.
- `zed-dmls`: the Zed extension that launches and configures DMLS.

DMLS owns protocol transport, document snapshots, workspace indexing,
capability negotiation, and publication. Darkmatter owns Markdown parsing,
frontmatter spans, SimplifiedSchema, expression parsing, schema selection, and
validation. Do not fork those authorities in the server.

## Passive-analysis contract

Editor analysis must be safe for every keystroke:

- No shell execution or interpolation effects.
- No remote fetch, credential lookup, or implicit network access.
- No file mutation.
- No ambient CWD/repository recapture for an already-open document.
- No target-specific rendering required to classify a problem.

Use source text plus captured document/workspace context. Keep incomplete syntax
recoverable where possible and publish typed diagnostics with stable ranges.

## File-resolution contexts

User-facing contract: `dmls/docs/file-references.md`. Code: `dmls/src/context.rs`.

- `RunOptions::new(snapshot)`: `main.rs` calls `RequestSnapshot::from_process()`
  once and hands it to the server (and to `--bench-index`). Nothing else in
  DMLS reads process `HOME`, environment, or CWD for resolution.
- `RepositoryContexts` (shared `Arc`, on `ServerState.contexts`) caches one
  `build_resolution_context` result per repository root (key from
  `biscuit_file::find_git_root`; a document in no repository keys its folder),
  failures included. `for_document(path)` derives with `for_source`; a path
  whose folder does not exist yet keys its nearest existing ancestor (not
  cached under the absent folder);
  `for_untitled(roots)` needs exactly one repository across the folders.
- Every provider resolves through `DocumentContext.resolution`
  (`ctx.file_context()` is `Result<&FileResolutionContext, &ContextFailure>`,
  `ctx.resolve_reference(raw)`; no context is ever an `Option`, which the
  context guard enforces). A failed resolution
  means **no** resolution: never reintroduce a lexical join (the old
  `normalize_join` is deleted). `providers/diagnostics.rs` publishes the one
  `dm.context.build_failure` diagnostic. With a failed context the overlay
  assembles no schema at all (`SchemaOutcome::Ready(None)`): `$schema` and
  trigger payloads cannot resolve without one, and `DarkmatterSchemas::new`
  requires a context.
- User-facing docs: `darkmatter/docs/lsp/indexing.md` (startup order, file
  list, on-demand parsing, the index build and store, log lines) and
  `darkmatter/docs/lsp/configuration.md` (`.dmls.toml`, the `[workspace]`
  `root`/`include`/`exclude` keys). Update them with any behavior change here.
- Startup lists files and parses only open buffers. `discover_workspace`
  returns Markdown (`include`/`exclude`) and YAML (`exclude` only) paths,
  with `require_git(false)`, `.git` skipped, symlinks not followed, no
  contents read, and walk errors marking the list incomplete; it runs on a
  background thread (progress token `dmls/startup-index`) and reaches the
  dispatch thread as an `Internal` event on the router's `select!`, which owns
  every index mutation. `WorkspaceIndex` holds the list: every listed
  Markdown file is a graph document, unparsed until needed
  (`DocumentRecord::parsed == false`, root node only, anchors to it
  unchecked). Parse on demand with `prepare_targets` (fragment links, heading
  wiki links, the transclusion closure) or `ensure_parsed`; a disk change
  marks a parse stale (xxHash reuse on re-read, a failed read drops it); open
  buffers override disk until `close_buffer`. Diagnostics that depend on which paths
  exist are withheld while `WorkspaceGraph::listing()` is `Pending`
  (`router::listing_gates`).
- Startup (the overlay lock is not held across preparation I/O): the
  registry worker owns all preparation. `PendingRegistries::begin_startup`
  queues `RegistryJob::Startup(StartupPhase::Initial)` (a pass over
  `OverlayState::workspace_probes`: a probe document `.dmls-workspace` in
  each folder, catalog package and area inside it, and monorepo
  first-directory fallback area with a `schemas` folder, `fallback_areas`)
  while `router::spawn_startup` runs only the file-list walk at once (its
  `filter_entry` also records each directory holding `.git` as
  `DiscoveryReport::repositories`). `Internal::FileList` is installed as
  soon as it arrives (`ServerState::install_file_list`, logs `workspace
  files listed markdown yaml duplicates elapsed_ms`); the dispatch thread
  queues `StartupPhase::Discovered` only after **both** that and
  `Internal::StartupPhase{Initial}`, and only when
  `set_workspace_repositories` changed the set. After the last phase
  `Router::finish_startup` logs `schema registry ready` (or `… initialized
  with failures` when `failed_scopes > 0`; one line; `elapsed_ms` is
  probe-preparation time only) then sends `RegistryReady` and
  `RegistryPrepared{Startup}`. Startup counts as **one** outstanding job
  from server start to that line, so `flush_server`/`registry_jobs_until_idle`
  wait for it; shutdown (`PendingRegistries::shut_down`) closes the queue,
  drops startup, and zeroes the count. A re-list
  (`ServerState::relist`: rescan, config or ignore-file change) logs
  `workspace rescan complete` with the same fields, and queues
  `RegistryJob::Workspace` when its repository set changed (as does a
  watched `.git` change, `ServerState::note_repository_change`); a ready
  index build logs `index store revalidated markdown unchanged reparsed
  removed trigger elapsed_ms` (counts summed over its rounds, elapsed from the
  first waiter, including any file-list wait). Every workspace log line,
  including the store's (`index store opened`, `… unavailable, using
  memory`, `… recreated`, `… sweep`; `RootFacts`/`WorkspaceFacts::open` take
  the identifier), carries `workspace=` (`workspace::workspace_identifier`:
  the client's folder URIs, comma-joined, one line per server). Log string
  fields with `%` so they print unquoted. Never log file contents or heading
  text; `tests/l1/index_store_log_lines.rs` asserts each store line once.
- The index build (`index_build.rs`, router): references, rename,
  `willRenameFiles`, and `workspace/symbol` (`Trigger::for_method`; never
  `prepareRename`) are parked as `Waiter`s with their own `RequestTimings`
  while the store is not ready (`Router::needs_index_build`).
  `IndexBuildState` (`NotStarted`/`Building(Build)`/`Ready`/`Failed`) holds
  at most one `Build`, whose rounds each run one store pass on a thread
  (`FactsPlan::Full`, then `Paths(touched)`); the dispatch thread
  (`finish_index_round`) starts another round while anything changed during
  the last. A listed file the pass could not read, or found missing, fails
  the build (`RequestFailed`, file named) unless it changed meanwhile;
  cancelling the last waiter drops the build (its `Drop` sets the cancel
  flag; rows already written stay); shutdown answers waiters
  `ServerCancelled`. Progress token `dmls/index`. There is **no** production
  graph over every listed file (the full in-memory build is deleted;
  `tests/l1/full_index_removal_guard.rs` rejects its names in `src/`): the
  live snapshot holds open buffers and lazily parsed targets only, and a
  whole-workspace graph exists only as the test `Oracle`.
- `dmls --bench-index <dir>` (`bench.rs`): `bench_cold` (list, create and
  fill a store in a caller-given directory) and `bench_warm` (open,
  revalidate, then references, heading rename, and workspace symbols as the
  server answers them, plus the peak resident memory the warm half adds).
  The binary runs the warm half in a child process (internal
  `--bench-warm <store dir>`, not in the usage text) so the cold fill's peak
  does not mask it, over a temporary store directory it removes;
  `bench_index` runs both in one process (tests:
  `tests/l1/bench_index.rs`).
- Trigger registries (`registry_jobs.rs`, router): the dispatch thread only
  looks registries up (`TriggerRegistries::lookup`/`is_fresh`,
  `OverlayState::registry_demand`); it never prepares one. A document whose
  registry is not fresh gets one `RegistryJob::Document` on the registry
  worker (`spawn_registry_worker`); schema-dependent requests
  (`SCHEMA_DEPENDENT`) park as `Waiter`s on it (`Router::proceed` checks the
  index build, then the registry), `refresh_diagnostics` holds the
  document's publish until it installs, and refreshes schedule a workspace
  pass (`ServerState::prepare_workspace_registries`). `RegistryQueue` has a
  document lane, a startup-phase lane, a presentation lane, and one workspace
  slot (`Idle`/`Queued`/`Running`/`RequestedAgain`, changed under one lock by both
  threads): documents always go first, then startup phases, then the
  workspace pass, then host presentations (below; one per `HostsKey`, newest
  wins, never counted in `outstanding`, nothing waits; none is queued until
  startup is done, or it could hold up startup's second phase); schedules merge into one queued pass or one follow-up, and
  a running pass (`RegistryWorker::run_pass`, for both kinds) runs waiting
  document jobs before each probe. `outstanding` counts each queued document
  job, the queued/running pass and its follow-up, and startup (one). No two
  server preparations overlap (one worker thread;
  `work_counters::peak_concurrent_registry_scans` proves it in tests). A
  `didChangeConfiguration` with an unchanged effective config invalidates no
  registry and schedules nothing (`update_config`). A *changed* one drops
  the cached contexts. An open document is then refreshed immediately and
  again when its re-prepared registry installs, so under load one change
  can log two validations. A test that counts per-change events must
  `flush_server`, drain the buffered diagnostics, and judge every new
  event, never "exactly one" (`validation_timing_log::settled_events`).
  `is_fresh` comparing the
  context re-prepares a document whose context rebuilt differently. Test
  seams: `StartupHooks::registry_gate` holds each job,
  `registry_probe_gate` (`LspFixture::start_with_registry_probe_gate`,
  `StartupEvent::WorkspaceProbePreparing`) holds each workspace-pass probe,
  `startup_probe_gate` (`start_with_startup_probe_gate`,
  `StartupEvent::StartupProbePreparing(phase)`) holds each startup probe
  preparation **after its reads, before its install** (so a change then
  leaves the scope stale; a fresh probe never waits),
  `StartupEvent::StartupPhaseFinished(phase)` marks each phase handled,
  `LspFixture::startup_events_until` reads the event sequence, and
  `LspFixture::registry_jobs_until_idle` returns the finished job kinds in
  order. Preparation is `begin` (lock) → `Preparation::run` (no lock) → `install`
  (lock; an older `seq` is dropped, a change since `begin` leaves it
  stale). `OverlayState::for_document` (no server) prepares inline; the
  router uses `for_document_timed`, lookup only. Cancelling a registry
  waiter keeps the job; shutdown answers waiters `ServerCancelled`.
- Read-ahead (`inbox.rs`): the `dmls-inbox` pump thread feeds a bounded
  channel and `Router::run` drains it into the admitted queue (32 each);
  nothing reads `connection.receiver` after the handshake. Each loop turn
  handles one message, then `service_ready_work` (one ready `Internal`, due
  timers). `Router::proceed` handles every admitted `$/cancelRequest` for its
  request first, so a request cancelled before dispatch or resumption starts
  nothing. `shutdown` waits for its `exit` on the inbox, through
  `lsp-server`'s own `handle_shutdown`. Dropping `Inbox` joins the pump. Test
  seams: `LspFixture::barrier()` (`dmls/test/barrier`, honored only with an
  observer) waits for its own `StartupEvent::Barrier(token)`;
  `start_with_inbox_gate` + `hold_inbox` (waits until dispatch is blocked,
  `InboxHeld`) / `queue_inbox_hold` / `wait_for_admitted(method)` /
  `release_inbox_hold` stage messages behind a held dispatch. An admitted
  hold is not yet a blocked dispatch: wait for `InboxHeld` before asserting
  what happens behind it. `StartupEvent` is not `Copy`. Tests:
  `tests/l1/inbox.rs`, `stdio_subprocess.rs`.
- Coalescing (`router/pending_refresh.rs`): handlers never publish open
  documents; they call `ServerState::request_refresh`/`request_refresh_all`,
  and `Router::flush_if_due` (last in each loop turn) flushes when the inbox
  is empty or the oldest request waited 500 ms on `ServerState::clock`. Two
  direct exceptions: `didClose` publishes the closed file's diagnostics, and
  the startup file list flushes before it ends its progress. `didChange` only
  stores text; `ServerState::commit_edits` indexes it before any other
  message (`commit_edits_between_messages` for internals, timers, and
  responses). A new entry point into dispatch must commit first. Flush =
  `refresh_batches` counter + one `BatchEvent` log line.
- Affected documents: `didOpen`, `didClose`, `didSave`, `commit_edits`, and
  `apply_watched_changes` collect an `overlay::InputOwners` (URIs, paths,
  `registries_stale`) and end with `ServerState::request_affected(&owners)`,
  once the change is applied everywhere; `registries_stale` refreshes all.
  It adds every document whose `graph::GraphFacts` differ from
  `ServerState::graph_facts`, the facts its last refresh read. A path that
  can leave a referenced document unparsed or stale (close, watched change)
  calls `prepare_open_documents` first, or the facts compare against an
  unread target. A new graph-derived finding must be covered by
  `GraphFacts`; a new schema read outside `schema_for` is caught by the
  `observed::collect` around the provider chain (`record_schema_reads`); a
  new **existence probe** is covered only by the refresh-all for creations
  and deletions (`changes_existence`, `is_unsaved_file`). A stale schema
  entry is dropped and the document's `input_epoch` moves, which changes
  `schema_for`'s `base_key` and so every cache (and slot demand) keyed on it.
  Tests: `tests/l1/affected_refresh.rs` (write every document to disk before
  opening it, or the open refreshes everything).
- Analysis reuse (`router/analysis_memo.rs`, tests
  `tests/l1/analysis_reuse.rs`): one entry per open document holds its
  overlay and the provider diagnostics run over it.
  `ServerState::with_document_over` reuses the overlay while
  `AnalysisInputs` match: `state_epoch`, `OverlayState::installed_stamp`, and
  the context generation. `ServerState::provider_diagnostics(ctx)` (never
  `registry.diagnostics` from the router) also needs the same graph `Arc`,
  and keeps nothing for a request graph. A new way into dispatch that can
  change state must call `state_changed()` after committing edits; a new
  kind of worker install that an overlay reads must join `InstalledStamp`.
  One exception: `Internal::PresentationPrepared` does not advance
  `state_epoch`, because a host presentation changes hover text alone. It
  moves only `InstalledStamp::presentations`; a stamp equal but for that
  (`analyzes_like`) keeps the provider diagnostics and goes through
  `OverlayState::present_again`, which swaps `DocumentOverlay::{projection,
  host}` and keeps the same `FrontmatterAnalysis`, whose event occurrences
  the kept findings still look up.
  The slot part of the stamp is taken after the build
  (`OverlayState::after_build`), because the build's own slot demand
  advances it. Only a refresh stores `graph_facts`: a request must not, or
  its document would look already published.
- Tests: **a response does not prove a publication or a slot/registry job
  demand.** Use `barrier()` (commits, flushes, acknowledges);
  `flush_server`, `wait_for_registry_jobs`, and `registry_jobs_until_idle`
  include one. `barrier()` discards the startup events before its own, so
  wait for an expected worker event first. Behind `hold_inbox`, a ready
  background result is handled right after the hold ends, before the next
  queued message. Model: `tests/l1/coalescing.rs`.
- L1 sessions: `LspFixture::initialize` waits for the list
  (`StartupEvent::FileListInstalled`, which now **precedes** `RegistryReady`)
  and for the startup `RegistryPrepared` (`wait_for_startup_events`),
  `initialize_unlisted` for neither (a test that holds the walk must not
  `flush_server` before releasing it: startup is still outstanding); `start_with_file_list_gate` holds the walk and
  `start_with_index_round_gate` holds each build round after its store pass
  (`wait_for_event(IndexRoundRead)`, `release_index_round`,
  `open_index_round_gate`); `start_with_registry_gate` holds each registry
  job after startup (`wait_for_event(RegistryPreparing)`,
  `release_registry_job`, `open_registry_gate`), and
  `wait_for_registry_prepared`/`next_registry_prepared` return the thread a
  job ran on. `flush_server` is a `workspace/symbol` round trip that also
  waits for every queued registry job (`RegistryJobsOutstanding` events) and
  host presentation (`PresentationJobsOutstanding`; `initialize` waits for
  those too, so a later hover is the projected one) and
  buffers what they published; `round_trip` does not wait for jobs. Since
  `workspace/symbol` runs the index build, a parse-counting test must not
  use either as a barrier, and its response lists a `File` symbol per
  document beside each heading. `work_counters::registry_scan_threads`
  names every thread a registry scan ran on.
  Startup's registry preparation publishes a skipped trigger file's
  (unversioned) warning before any open; wait for the versioned one.
- The graph takes `&dyn DocumentContexts` (`WorkspaceIndex::new(contexts)`):
  `arena::locate` takes the first planned candidate when it is a graph
  document (listed or open; no probe), else resolves through
  `FileReference::resolve_detailed_with_presence` with graph documents as the
  presence predicate, so a candidate holding no file that is a graph document
  (an unsaved buffer) matches at its own place in the order, before any later
  candidate's file; an `Io` probe failure stays a broken path. An existing file outside the list is `EdgeTarget::File`, never
  a broken link; the list decides graph documents, never existence. A
  Markdown `File` target an open document needs (`prepare_targets`, hover,
  definition, anchor completion) is parsed as a dependency
  (`DocumentRecord::dependency`: headings, transclusions, and summary only; excluded
  from wiki candidates, path completion, workspace symbols, `transcluded_by`,
  and the index store; its folder joins the schema-location watches; tests in
  `tests/l1/referenced_targets.rs`). Opening a dependency is a role change:
  `open_buffer` rebuilds even when the text's hash is unchanged, so never
  gate publication on the content hash alone. Tests use `context::test_support`
  (`abs`, `workspace_contexts`, `resolution_for`) because a context rejects a
  rootless `/w` path on Windows; integration tests use `FixedContext` or a
  real `RepositoryContexts`; empty graphs use `NoContexts`
  (`ContextFailure::NotProvided`).
- Wiki candidates come from a caller-supplied `wiki::WikiUniverse` (one slot
  per file, canonicalized against its wiki roots), not from the graph's
  documents: `build_with_roots`/`build_listed` take it, table construction
  appends any graph document it lacks (a dependency as an unmatchable slot),
  and every wiki matcher call indexes `graph.wiki_universe().docs()` by
  `wiki_slot(doc)` / `slot_document(slot)`, never by `DocumentId`. A graph
  over a few documents therefore judges ambiguity and rename spellings
  against the whole universe: an ambiguous link lists only in-graph
  candidates, and a unique match outside the graph is
  `WikiResolution::OutsideGraph` (no edge, no diagnostic).
  `WorkspaceIndex::rebuild` passes its own file list plus non-dependency
  documents; `WorkspaceGraph::build` (tests) passes its documents. The
  equivalence tests are `tests/l1/wiki_universe_equivalence.rs`
  (`Oracle::scoped`, `UniverseScope`).
- Live rebuilds reuse path-derived state (`docs/lsp/architecture.md`,
  "Rebuilding the live snapshot"). `WorkspaceIndex::wiki_universe` returns
  the cached `Arc<WikiUniverse>` while sorted candidates (listed + parsed
  non-dependencies), sorted dependencies, and ordered wiki roots compare
  equal; it prepopulates dependencies as unmatchable slots after the
  candidates. The private `DocumentTable` (records, `by_path`, slot map,
  basename `KeyIndex`, portability collisions) is shared when
  `DocumentTable::matches`: same sorted parsed∪listed paths, dependency
  flags, `Listing` (all three states distinct), and `Arc::ptr_eq` universe.
  Only `build_listed_reusing` (called only by `rebuild`) reuses; public
  builders always build fresh and serve as the uncached oracle. Content
  (nodes, edges, headings, `FrontmatterKey`s/`key_by_name`, resolutions,
  awaited paths, reverse index) is rebuilt every snapshot; never put
  content-derived or existence facts in the table. Roots first:
  `DocumentId(d)`'s root is `NodeId(d)`; node/edge IDs are snapshot-local,
  so tests compare paths and spans, never IDs across snapshots.
  `DocumentRecord<'a>` is a borrowed `Copy` view.
- `index_store` (persistent per-file facts behind references, rename, and
  workspace symbols, which answer only from it): `FileFacts` is the
  R1 row (`from_index`/`into_index`, unstored fields empty), `keys` derives
  over-approximating candidate keys (joined key for `./`/`../`, joined plus
  file-name key for bare paths, file-name key for wiki and root-prefixed
  forms; both raw and Markdown-extension-elided final segments), and
  `IndexStore` is one root's `STRICT` SQLite store in WAL mode. Every row
  decode failure is `StoreFailure::Corrupt`, never an empty result. Each
  holder takes a shared `std::fs::File` lock on `<store>.lock`; the sweep and
  corruption repair need the exclusive lock. `RootFacts` is the infallible
  R12 ladder (recreate once at open, else `MemoryFacts` with one process-wide
  `warn`; after a mid-process switch, `take_switched()` tells the caller to
  revalidate). `StoreLocation::prepare` takes the `DMLS_CACHE_DIR` value and
  `user_cache_dir()` as parameters, so the module reads no environment.
  User-facing contract (location, lock and sweep, multiple processes, the
  ladder, sizing, network-filesystem limit): `docs/lsp/indexing.md` "The
  index store"; `DMLS_CACHE_DIR` and why it is no `.dmls.toml` key:
  `docs/lsp/configuration.md`; the request graph's external wiki universe:
  `docs/lsp/architecture.md`. Update those pages with any store change.
  Bump `FACTS_VERSION` for any extraction change; the golden test
  (`tests/l1/index_store_facts.rs`, regenerate with `DMLS_UPDATE_GOLDEN=1`)
  refuses to regenerate without the bump. Tests: `tests/l1/index_store_*.rs`
  and the ladder's unit tests in `src/index_store/source_tests.rs`.
- Store wiring: `WorkspaceFacts` (`index_store/workspace.rs`) holds one
  `RootFacts` per effective root plus the hash of every file read in this
  process. `revalidate` (full pass, deletes missing rows) and `refresh` (a
  few paths) read and hash in parallel and re-parse only rows that differ,
  reusing any supplied parse whose hash matches the bytes (open buffers, and
  for a refresh the index's own parses); `request_documents` overlays
  buffers and never writes. Ready =
  `mark_ready` after a round with no touched paths, same roots, every listed
  path verified; a store switch withdraws it. The router side is
  `router/facts.rs`: `StoreInputs` takes `DMLS_CACHE_DIR` and
  `biscuit_file::user_cache_dir_from(env, home)` from the request snapshot
  (no ambient read; the fixture snapshot's home puts test stores under the
  workspace), each build round runs a `FactsPlan` pass on its thread
  (`Full` first, then `Paths(touched)`; `Full` again after a switch), events
  after ready refresh at once (client watching) or wait for the next save
  (fallback; the save also hands over what `recheck_parsed` found changed),
  and closing a buffer counts as a change to its path. Every rename first
  refreshes its
  closed target and closed candidates (`refresh_rename_referrers`, before the
  graph is built: a stale span would make the provider drop the edit); in
  fallback mode a rename waits for its own full pass (`Router::revalidated`).
  Session tests: `tests/l1/index_store_live.rs`; set `DMLS_CACHE_DIR` in the
  snapshot env.
- Store-backed requests: `WorkspaceFacts::candidates_for(targets, listed)`
  (union over roots, listed paths only, once per path),
  `request_graph(targets, listed, overlay, universe, contexts)` (candidates +
  listed targets + overlay into `build_with_roots`, universe = the live
  snapshot's `shared_wiki_universe()`), and `symbol_documents(listed,
  overlay)` (stored headings, no graph). Router: `ServerState::request_graph`
  (overlay = open buffers + unlisted targets' `disk_parse`),
  `reference_targets` (document + `providers::reference_target_at`),
  `with_document_over(uri, graph, f)`. `Provider::workspace_symbols` takes
  `&[SymbolDocument]` (`(path, Vec<HeadingFact>)`);
  `symbols::graph_symbol_documents` adapts a graph (the oracle uses it).
  Equivalence with the oracle at every corpus probe:
  `tests/l1/index_store_requests.rs` (`Oracle::*_over(graph, ...)`); restart,
  two-root, nested-root sessions: `index_store_sessions.rs`; spawned binary:
  `index_store_stdio.rs`. A `../` link out of a workspace folder resolves only
  inside a repository (no store involved); give a cross-root fixture a `.git`.
- Invalidation: every watched path calls `invalidate_contexts`, which
  `relink`s the graph only when an entry dropped. An ordinary path drops
  none. A `.git` path drops ancestor-keyed entries and folder keys inside the
  repository; a sniff discovery input (`sniff::filesystem::repo::is_discovery_input`)
  drops the entry of every repository around it (an entry of a folder in no
  repository has only the `.git` rule). `apply_watched_changes` refreshes all
  when an entry dropped, and passes `apply_disk_changes` a `reresolve` flag
  when a change created or deleted a file but dropped nothing (an unlisted
  link target such as an image has no other trigger).
  The workspace registration watches `**/*.yaml|yml`,
  `watch::FILE_LIST_INPUT_NAMES` (`.gitignore`, `.ignore`, `.dmls.toml`:
  re-list), sniff's `discovery_input_globs()`, and `**/.git/config`. Only
  `is_git_metadata` paths are never indexed: `pnpm-workspace.yaml` is both a
  discovery input and listed YAML. Repositories rooted outside every workspace
  folder get `dmls-repository-discovery-watchers`
  (`Router::sync_discovery_watches`, after every message); a client without
  `relativePatternSupport`, or one that rejects it
  (`discovery_watch_fallback`), gets `rescan_discovery_inputs` on `didSave`.
  Rescan mode diffs `scan_discovery_inputs` per root in
  `compared_discovery_roots`; a root's first scan is its baseline and reports
  nothing. Config reload clears all.
- A context generation is mixed into the schema and YAML contract keys, so a
  broad context drop hides a missing dependency. A recursive (`%`) reference
  probes no file by name; its folders are recorded as `search_roots`
  (`simplified_schema::resolve::observed`), and `overlay::found_by_search`
  decides whether a reported file or folder may now change the selection.
  Every cache consults it (schema, standalone, contract, registry, host, slot
  reads, including work in flight); path-less invalidations drop schemas with
  roots (`invalidate_searched_schemas`). Work that finds a `%` file outside an
  `observed::collect` frame is invisible to it. A registry install re-versions
  every document it serves, which hides a missing drop: test with a document
  outside the workspace folder (`generation_reads::outside_session`).
- Schema-location
  watches (`schema_watch_registration` over `watch::WatchedFolder`s from
  `OverlayState::trigger_watch_folders` and `host_watch_folders`: `<parent>` + `<folder>/*` for a
  present folder; nearest existing ancestor + `<rel>` and `<rel>/*` for one
  absent at preparation, its `absent_base` recorded then so syncing reads
  nothing and a folder appearing changes the set; plus `**/*.yaml|yml|json`
  below each outermost `OverlayState::watched_search_roots`) are re-synced after every
  message when the client has `relativePatternSupport`; without it, or on a
  rejected registration, `schema_watch_fallback` makes every save mark the
  registries stale. A rejected workspace registration switches to
  `ServerRescan`.
- The overlay schema cache key includes
  `darkmatter::markdown::compose::file_resolution_context_identity(context)`
  (the same exhaustive encoding the compose graph identity uses: source,
  `cwd`, repository/package/area roots, home, launch `@` scope, sorted
  environment, magic and vault roots, tree root and origin) plus the
  resolution's `generation()`, so the same text under another context (a
  different `^` root or `SCHEMAS_DIR`) re-assembles and a rebuilt context
  re-validates file values. Never hand-roll a context hash in DMLS. The
  trigger registry enters the key as its install `version`, and the
  registry's envelopes and payload files are left out of the cache's
  re-hashed dependencies (the registry cache tracks them).
- Hover and the type details of expression completion read a
  **presentation view**, everything else the ordinary one.
  Ordinary preparation stores every value-reachable structured named type
  (even one used once); hover keeps the pre-change display, where a type
  used at one authored site shows inline, through
  `simplified_schema::resolve::presentation::with_legacy_sharing`. Each
  preparation seam but the registered hosts' builds the projection beside
  the ordinary result from the same inputs: `InstalledRegistry::presentation` (a second
  `scan_with_source` over the filled root contents, only when a payload
  stores a definition) and `DocumentOverlay::projection` (a second
  `schema::assemble` with those, in the same open-buffer scope and cache
  entry, only when the bundle `stores_definitions`). It is not a field of
  `SchemaBundle`: replacing that `Arc` would replace the analysis.
  `InstalledHosts::presentation` (`HostPresentation::{Pending, Ready,
  Failed}`) is prepared **after** the load installs, by a `PresentationJob`
  over the load's verified snapshots (`LoadedRegistrations::reprepared`) in
  the worker's last lane. `after_message` queues one per installed, nonempty,
  pending version (`take_presentation_jobs`); a same-effect reload keeps it,
  a replaced version refuses it, and `Failed` is not retried. A cache built
  while it was pending holds what its projection was assembled from
  (`CachedSchema::awaited`, the YAML contract entry's `awaited`) and the
  first read after the install assembles it again over those retained texts
  (`over_retained_reads`, whose guard refuses any other file). A document
  without frontmatter never has a registered host (a trigger must require a
  key), so its cache needs none of this. Test with
  `start_with_presentation_gate` (`release_presentation`,
  `open_presentation_gate`); the one worker blocks at that gate, so queue a
  document's own job before it. Model: `tests/l1/host_presentations.rs`.
  `FrontmatterAnalysis::presentation` is the analysis over it, sharing the scalar typing store and inventory;
  `DocumentOverlay::presentation` swaps both in, with the host view's
  projection (`HostView::presentation`: the selected profile's catalog
  from `InstalledHosts::presentation`, matched by manifest path), and
  `ProviderRegistry::hover` hands every provider that overlay. Host-global
  and `current` member completion (`host_global_candidates`, whose
  `member_summary` shows a single-use stored member as `object` and a
  shared one by name) reads `dsl.rs::presented_host_catalogs`; call checks,
  member diagnostics, and typing keep `host_catalogs`. Tests:
  `host_globals::a_single_use_named_*`. A failed projection leaves hover on
  the ordinary view. Expression completion
  (`{{ }}` bodies, `local.`, `::map`/`::filter` headers and options,
  nested sources, inline callbacks, frontmatter and lifecycle values)
  builds both site scopes through `dsl.rs::with_site_scopes`: the ordinary
  scope decides which labels are legal and which sources iterate, and
  `expressions::scoped_completion_candidates` formats each local's
  `local: <type>` detail from the presentation scope, so a single-use
  stored local reads inline and a shared one keeps its name. A local's
  members are enumerated with `Shape::with_member_references_opened`,
  which opens a stored type even when its use is constrained
  (`Contact(min-keys(1))`); never enumerate through the guard-oriented
  `with_references_opened`, which keeps such a use closed. Member order
  comes from the presentation scope too: Darkmatter's type scope sorts a
  union's alternatives by their serialized shapes, so a stored nested type
  (spelled by name) can reorder them, and
  `expressions::rank_by_presentation` reorders the ordinary keys the
  presentation scope also lists into its order, in the slots they hold
  (a key it lacks keeps its place). Callers filter that list (a nested
  source's iterable check) and `retain_completion_order` derives
  `sortText` from it; never order members from the ordinary scope alone
  or add a normalization rule to the type scope for display. Tests:
  `collection_editor::{a_constrained_stored_use_completes_the_members_its_inline_form_does,
  a_single_use_stored_local_keeps_its_inline_completion_detail,
  stored_nested_types_keep_the_inline_member_order_of_two_alternatives}`.
  Whole YAML documents get theirs from the contract job
  (`yaml_contract.rs::prepare`): the entry's `presentation` is a second
  `prepare_yaml_contract` under the projection, in the same
  `buffers::with_reads_retained` scope and observation, with
  `InstalledKinds::presentation` (a second `KindRegistry::build` in the
  registry job's retained-read scope, only when a schema-root definition
  stores one) and `InstalledHosts::presentation`; a configuration file uses
  `ConfigurationFile::presented`. `yaml_document.rs` makes it
  `YamlState::projection`. Shipped kind definitions come from the artifact
  and are not projected. A resolved template is projected without
  evaluating: `SlotSession` pins the slot values
  (`PendingSchema::resolve_recording`), and a resolution asked under the
  mode replays them (`PendingSchema::replay`) instead of evaluating or
  caching, so the request path's pinned assembly serves the projection.
  The pinned values also carry the reads the slot host admitted for a
  template type's returned definition (`box@./types.yaml` from a slot),
  with the exact texts read (a verified bundle's member bytes inside an
  installed host) and the file each reference selected
  (`buffers::Selections`). The replay selects those files again without
  probing (a closer `%` match, a deleted match, or a file replaced by a
  folder changes nothing), makes exactly those reads, from memory, and
  refuses any other, so a returned import projects inline too; a replay
  that still fails (a read nothing recorded) leaves hover on the pinned
  ordinary resolution. Tests:
  `schema_slots_editor::{an_inline_template_returning_an_import_hovers_the_single_use_inline,
  an_installed_hosts_template_returning_a_member_import_hovers_inline_from_the_release,
  a_save_of_a_returned_import_advances_both_views,
  an_inline_templates_recursive_import_replays_its_recorded_selection}`.
  Both views of one generation read each schema source once, from the file
  the first selection chose: the
  document's two `schema::assemble` calls (`overlay/mod.rs`), the trigger
  registry's two `scan_with_source` calls (`registry.rs::Preparation::run`,
  imports outside every root included), the kind registry's two builds, and
  the two YAML contracts each run in one `buffers::with_reads_retained`
  scope, which also keeps each reference's selection (a file appearing
  closer between the passes never reaches the projection), and the cache
  dependencies are hashed from the texts that scope read
  (`buffers::recording`), never from a second read a save could have
  changed; the selection's probes stay recorded, so a later save starts a
  fresh selection. The authoring facts built beside the schema use the same
  selections and texts: a Markdown document's passive template assembly,
  `SchemaReferenceFacts` (`$schema` preview, hover, Go to Definition, and
  document links), named-type catalog (definition, hover, completion,
  `$extends`, spreads, alias targets, related diagnostic locations), and
  suggestion lint run under a snapshot of the assembly's recorded texts and
  `Selections` (`buffers::recording_with_selections`, `insert_selections`);
  a whole YAML document's contract job runs all of `prepare` in one
  `with_reads_retained` scope (`ContractJob::run`); and a standalone schema
  document's catalog, check, and lint share one scope
  (`OverlayCache::resolve_standalone`). Tests: the R4-F1 group of
  `generation_reads`, each with a `*_when_files_are_stable` control.
  Installed hosts are never loaded twice: the projection is
  `LoadedRegistrations::reprepared` over the ordinary load's verified
  snapshots (`hosts.rs::HostPreparation::run`), so it has the same release
  and dependencies. Tests: `generation_reads::*` (a save lands at a
  source's second open, `generation_reads::save_at_open`, or a closer `%`
  match appears at its first, `generation_reads::create_at_open`, over
  `simplified_schema::resolve::buffers::observe_opens`),
  `schema_slots_editor::a_resolved_local_slots_two_views_read_its_import_once`.
  The library's trigger-payload memo keys on the mode. Tests:
  `recursive_schema_editor::a_single_use_type_hovers_inline_while_completion_opens_its_stored_body`,
  `frontmatter_response_contracts::a3_loop_hovers_are_unchanged`,
  `yaml_document_editor::*_single_use_object_hovers_inline`,
  `registered_yaml_kinds::a_registered_kinds_single_use_object_hovers_inline`,
  `config_contracts::a_claudine_single_use_settings_object_hovers_inline`,
  `schema_slots_editor::a_resolved_local_slot_keeps_the_single_use_object_inline_on_hover`,
  `schema_slots_editor::a_selected_trigger_slots_single_use_object_hovers_inline_from_the_pins`.
- `$schema` navigation never resolves on its own: `overlay/references.rs`
  (`DocumentOverlay::schema_references`) selects each `$schema` string (the
  scalar, or each string item of a root union; `null`/numbers/aliases/inline
  mappings are not references) through `select_schema_file` in
  `schema_for`, beside assembly and from its exact inputs (last-good text,
  `roots.search_paths()`, `path.parent()`, the context). A registry error
  gives every fact `Err` (no root guessed). `CachedSchema.probes` (each
  attempted location and whether it existed) must be unchanged for a hit,
  and each selected file joins `collect_dep_hashes`.
  `providers/frontmatter.rs::schema_targets` links `Found`, else the
  `creation` path (never a sibling). A `NoMatch` file-reference problem
  without `caller_file` is not published (`diagnostics/frontmatter.rs`); `md`
  keeps the runtime eager check.
- Value hovers: each `Found` fact also carries `target: SchemaTargetPreview`
  (format, description, first 10 lines, total, verdict), built on the same
  cache miss from `simplified_schema::resolve::inspect_schema_target` and
  counted by `work_counters::schema_target_inspections`; a hover reads no
  file. A target is `Valid` when the schema assembled, else that one
  reference is re-resolved. `frontmatter::hover` order: `$schema` value
  (`frontmatter/schema_value_hover.rs`), meta-schema, expression/stack, then
  `file` value (`frontmatter/file_value_hover.rs`, probes disk; skipped for
  `{{ expr }}`/`$(...)`, kept for biscuit-file `{{VAR}}`), then key/schema
  hover. All wording lives in the pure `providers/reference_hover.rs`.
  User docs: `dmls/docs/hover.md` (every outcome) and `dmls/docs/file-references.md`.
- Body-link summaries: `DocumentIndex::summary` (`graph/substrate.rs::summary_text`,
  first nonempty, non-pending YAML string of `excerpt`/`summary`/`description`/`about`)
  is content state on the per-snapshot `DocumentState` (`Clone`, not `Copy`),
  exposed as `DocumentRecord::summary`; never in the shared `DocumentTable` or
  `FileFacts` (`into_index` yields `None`, so `FACTS_VERSION` is unchanged).
  `providers/hover.rs::resolved_hover` appends it last; existing target
  preparation and invalidation refresh it (`referenced_targets.rs` summary cells).
- `dmls/tests/l1/schema_roots_parity.rs` is the `md` vs DMLS parity gate for
  schema roots, applied triggers, bare-name `$schema`, and `$path`
  definition errors; DMLS shows missing required properties only with
  `[schema] strict = true`.
- `context_build_count()` is a process-wide work counter; L1 tests assert
  deltas (nextest runs one test per process). `work_counters::work_counts()`
  does the same for DMLS file reads, content hashes, Markdown document
  parses, schema-root enumerations, trigger-registry scans, and live-graph
  path work (`wiki_universes`, `wiki_path_facts`, `wiki_portability_keys`,
  `document_tables`; a content edit adds 0 to each), and for the editor work
  a message causes (`overlay_builds`, `provider_diagnostic_runs`,
  `refresh_batches`, `publishes`); route every
  new DMLS read/hash through its `read`/`read_to_string`/`hash_bytes`
  helpers. Timing that decides behavior reads a `clock::Clock`
  (`ManualClock` in tests). `log_capture::CapturedLogs` captures formatted
  `tracing` lines: `scoped` sees only the calling thread, `global` sees every
  thread (once per process). A test that runs `run_server` on its own thread
  wraps it in `tracing::dispatcher::with_default(&logs.dispatch(), ..)`
  instead (see `router/logging_tests.rs`); `initialized` never reaches
  dispatch, since `lsp_server`'s handshake consumes it.
- Trigger registries (`overlay/registry.rs`) are cached per document path
  and served with no I/O until invalidated. Root contents (listing, text,
  xxHash, classification) are shared across documents and fed to the
  library through `triggers::scan_with_source`, so a registry always equals
  `triggers::scan`. Invalidation enters only through
  `OverlayState::invalidate_trigger_inputs` (watched events, any YAML or JSON
  `didSave`, including an open buffer) and
  `invalidate_all_trigger_registries` (rescan, config reload, manifest
  change). A test that edits a schema file on disk must send one of those,
  or the edit is invisible by design. `Dependencies::searched` holds the
  normalized `TriggerRegistry::searched_locations()`; an event at a
  candidate, or at a folder above one (`candidate.starts_with(event)`),
  affects the scope. A failed preparation carries the replaced scope's
  `searched`, `folders`, and `search_roots` (`Preparation::carried`) so the broken file's
  folder stays watched. A directory event for `schemas/shared` is already
  covered by the folder rule (its parent holds the payload), so a test of the
  folder-above-a-candidate rule needs a nested absent folder
  (`schemas/shared/deep/` under an existing `schemas/shared/`). Protocol tests:
  `tests/l1/searched_candidates.rs`.
- Skipped (invalid) triggers: a scan with findings is `Outcome::Ready` and
  installs its valid subset, even an empty one; there is no last-good
  retention for them, and `failed_scopes` never counts them (only
  `failed_triggers`). `TriggerRegistries::reconcile_warnings` runs after
  every install: it folds every scope's served findings (stale scopes
  included, by sorted scope path, keyed by `InvalidTriggerFinding::identity`)
  and diffs them with the published set, pushing a
  `TriggerDiagnosticTransition { path, finding }` and one `warn` log
  (`ignoring invalid schema trigger …`, `trigger=`, `code=`) only for a new
  or changed finding, and a clear plus `info` (`invalid schema trigger no
  longer reported`) when no scope reports it. Embedded findings are logged,
  never published. Closed files get `diagnostics::frontmatter::invalid_trigger_diagnostic`
  (warning, line of a YAML error, related information = `cause_path`); an
  open trigger whose buffer envelope parses gets
  `SuggestionState::TriggerWarning` from `finding_for`, while a malformed
  buffer keeps the strict `TriggerError` (the typed cause classification) and wins,
  unless its YAML document report already owns the problem (see
  [Whole YAML documents](#whole-yaml-documents));
  `didClose` republishes the warning (`closed_file_diagnostics`). Triggered
  schemas only produce document diagnostics in `[schema] strict = true`, so
  a session test of trigger properties sets it. Tests:
  `tests/l1/invalid_trigger_warnings.rs`, the registry unit tests.
- Whole-scope failures (root I/O, a non-UTF-8 root file → `RootFailed`, never
  last-good; a case-fold collision → `TriggerFailed`, last-good) log through
  one record per (workspace boundary, document folder): `warn` when new,
  `debug` on a repeat, `info` on recovery; a cold failure logs `trigger
  registry unavailable`. They publish no trigger-file diagnostic. A
  `TriggerFailed` case can't be built on a case-insensitive file system; the
  unit test substitutes `Prepared::result`.
- Request timing (`request_timing`): the router starts a `RequestTimings` on
  `ServerState` at each dequeue and emits exactly one `CompletionEvent` per
  request or notification (`slow request`/`slow notification` at `warn` from
  500 ms, else `request complete`/`notification complete` at `debug`); a
  flush emits one `BatchEvent` (`diagnostics batch`) instead. Wrap
  new measured work in `timings.time(Stage::…, ..)`, call
  `record_wait(Wait::…)` when a request blocks on the file list or the
  index build (`Wait::Index`), and call `OverlayState::for_document_timed` from dispatch paths.
  A request parked on a registry job uses `begin_registry_wait`; `proceed`
  and `answer_waiter` call `end_registry_wait`, so `trigger_registry_wait_ms`
  sums every parked interval (requeue, cancel, shutdown included).
- Slow-validation log (`validation_timing`): `refresh_diagnostics` opens
  `validation_timing::collect`; schema work inside it runs in
  `validation_timing::part` (each a library `ValidationTimings::record`,
  absorbed), so other providers never count. Parts today: the registry
  freshness check and lookup (`ValidationStage::Discover.time`),
  `schema::assemble` (DMLS extension merge and baseline setup timed as
  `Resolve`), and the diagnostics `validate_with_options`. `schema_for`
  calls `note_assembly`; a ready bundle served from the overlay cache is
  reported as compile `hit`. Work a request does is recorded by
  `validation_timing::carry`, kept in the analysis memo, and absorbed by the
  refresh that publishes it. One event per refresh that reached `schema_for`
  or published such work (`slow schema validation` at `warn` when total >=
  `schema.slow_validation_ms`, default 200, else `schema validation
  complete` at `debug`). `schema_cache_key` excludes the threshold. Tests:
  `tests/l1/validation_timing_log.rs`.
- Payload memo (`simplified-schema/lib/src/triggers/assemble.rs::file_payload_memo`, process-wide,
  32-entry true LRU, successes only): keyed by what resolution reads, never
  the requester's folder — trigger path, payload value, schema roots, the
  requester's tree (`base_dir` + origin), `for_cwd(trigger folder)`, and
  `for_trusted_external_cwd(root)` per root; reuse also needs an unchanged
  fingerprint: dependency bytes, listings of roots, dependency folders, and
  every `ResolvedPayload::searched` candidate's folder, plus each candidate's
  kind (absent/file/dir/other). Only `NotFound`/`NotADirectory` are expected
  absence; any other read error yields no fingerprint (no hit, nothing
  stored). Tests inject that failure with the `#[cfg(test)]`
  `assemble::fail_observing(path)` guard, never permission bits. A test that
  a new nearer candidate misses must put it where no root or dependency
  folder listing changes (e.g. `shared/deep/` under an existing `shared/`),
  or it passes without the searched folding. Keying on the requester's
  context again makes every package folder miss (the original incident). Its
  tests are `payload_memo_tests.rs` (rely on nextest's process per test).
- Pass line: `run_pass` starts a `PayloadMemoTally` (thread-scoped, from
  `simplified_schema::triggers`) for the pass, and `run_document`
  starts its own so an interrupting document job is excluded;
  `run_workspace` logs `trigger registries prepared` at `debug` with
  `prepare_workspace_probe`'s `ProbeOutcome` counts. Startup phases do not
  log it. Tests: `tests/l1/registry_observability.rs`
  (`LspFixture::start_with_registry_gate_and_clock` for a `ManualClock`).
  `RunOptions::with_clock` injects the clock. Never log text, frontmatter
  values, or payloads; `lsp_server`'s own debug trace already prints full
  payloads, so a leak test must scope to `dmls`/`darkmatter` records.
- Log-assertion trap: `request_timing` logs a finished request as
  `request complete` (DEBUG) below its threshold and `slow request` (WARN)
  above it, and a loaded host crosses that threshold. A test that finds a
  request's completion line must match both messages, never `matching("request
  complete")` alone; likewise `validation_timing`'s `slow schema validation`
  WARN appears only under load, so never compare a whole captured sequence.
- Fixture traps: sniff recognizes a package only under a workspace manifest,
  and counts a declared member whose directory exists even without its own
  manifest. Inline `$schema` `file` is lazy (syntax only); use `file(eager)`
  to exercise resolution in validation.

## Features

DMLS projects Darkmatter's typed surfaces into LSP:

- Frontmatter and schema diagnostics with source spans.
- Schema-aware completion for keys, values, suggestions, literal-discriminated
  union arms, and named types (local names bare, `name@this` only for a
  built-in collision, imports with their target). An item of a single-arm
  scalar array (`enum(...)[]`, named `os[]`) is completed from the item
  definition (`array_item_def(array_item_atoms(..))`) through the same
  `def_value_completions` a scalar value uses, on `- ` lines and in flow
  lists; `suggest(...)` wins, and union/object arrays keep
  `union_item_completions`. Never add a second enum-member path.
- Named-type references (`overlay/named_types.rs`,
  `providers/frontmatter/named_references.rs`, `diagnostics/named_types.rs`):
  hover and go-to-definition on bare, `@this`, and cross-file spellings;
  `UnknownNamedType`/`ConstraintConflict`/`NonDescendingCycle`/`ImportCycle`
  publish as `schema/conflict`, `schema/cycle`, `schema/invalid-type`, `schema/malformed`, `schema/unknown` on the reference's
  `ImportName` span with each conflict participant as `relatedInformation`
  carrying its value (`` `max(5)` is declared here ``; see
  [schema.md](schema.md) for the scheme wording and located grammar
  failures, never re-derived by reparsing) (a
  non-descending cycle is ranged on the first cycle reference this document
  wrote; the others are related information). Standalone schema files
  resolve their references through `resolve::expand_named_types`. Imported
  files are dependency edges, and a failed assembly records the files its
  error names so a fix clears it; local references add no edge.
- Type keywords come from `schema_type_descriptors()` plus each descriptor's
  `aliases`; `alphanumeric` options come from its `type_options`, offered only
  while `SchemaCursorRole::Constraint.leading_group` is `Some` (no `;` yet).
  Definition hover adds `schema_type_descriptor` text and, for
  `alphanumeric`, `PropertyAtom::alphanumeric_options()` with the
  `AsciiCharSet` `Display` rendering.
- Frontmatter key hover on a stored definition (`$defs`, cyclic or shared
  acyclic) whose body resolves to two or more alternatives lists them as the
  inlined union did (`providers/frontmatter.rs::stored_union_type_line`);
  any other stored reference renders "`X` is defined as". Hovering opens only
  the top-level references of the hovered type.
- Expression completion, hover, and parse diagnostics inside
  expression-typed frontmatter.
- Type-definition string arguments (`providers/type_definition_argument.rs`):
  a string argument whose catalog parameter type is `type-definition`
  (`load_data`'s `as`; chosen by `function_type.parameters`, never by name)
  gets `frontmatter::type_definition_completions` (`NamedTypes::Withheld`:
  no `Name@this`) and `meta_schema_definition_hover_body`. It is found with
  `expression_region_at`'s `string_start`, then the shared parser (a
  recovered prefix when the text does not parse); positions map through the
  lexer's escapes and `ScalarProjection` (`cursor_offset`/`locate` for the
  cursor and hover range, so a folded or literal block argument hovers;
  `project`/`encode`, exact only, for edits). `frontmatter.rs` and `dsl.rs`
  dispatch to it first for their `Site`; the DSL completion declines every
  frontmatter offset (`offset < body_base`), so frontmatter expression items
  come from the frontmatter provider alone and are never duplicated. Callback members
  after `h.` come from `scoped_completion_candidates`' local-member step,
  typed only by `TypeScope`.
- Declared-shape object arguments (`providers/option_argument.rs`):
  an object literal that is a whole argument of a call whose catalog
  parameter (after dropping `null`) is an inline object (`load_data`'s
  `options`) completes its keys (not yet written, inserting `key: `), its
  `enum` members (quoted; bare inside an open quote), and `true`/`false`
  for a `boolean`; any other value returns `None` so expression completion
  runs. Keys and members come from `TypeExpr::InlineObject(shape)`, never a
  list; plain `object` parameters (`pr_list`) are unclaimed. The frame is
  recovered from `lex_spanned` tokens up to the cursor's partial (not a
  parse), over the same analyzed text as type-definition arguments
  (`type_definition_argument::expression_text`, which carries the
  Expression-typed value's synthetic-opener `shift`). Dispatched right after
  the type-definition check at both sites. Option diagnostics need no DMLS
  code: the library ranges `data/invalid-option` and a binder refusal on
  argument 2.
- Hover/documentation from typed descriptor catalogs.
- Hover shows the local narrowed type ("Type here") at body sites and
  inside expressions: `providers/dsl.rs::with_site_scope` builds
  `BodyGuards::scope_at` over `DeclaredTypes`, and `overlay/expressions.rs`
  `hover_markdown*` take a `site: &TypeScope` and refine it with
  `branch_scope`. Lifecycle/task `when` guards do not narrow the hover of
  frontmatter actions (call diagnostics in lifecycle stacks are narrowed;
  task bodies are not); see `dmls/docs/hover.md`.
- **Host selection.** `overlay/hosts.rs`: `HostRegistrations` (in
  `OverlayCache`, keyed by home + repository root + tree root + env) loads
  each configuration's `RegisteredHosts` passively (`load_passively` →
  `RegisteredHosts::load`), prepared by `prepare_need`/`prepare_hosts` with
  the registry's begin/run/install pattern; `registry_demand` reports a
  Markdown document with frontmatter whose configuration is stale, and
  `prepare_workspace_probe` prepares every workspace scope's (so a
  frontmatter-less document, which never waits, finds them). An install
  whose profiles (manifest + revision) and load error equal the previous
  one keeps its `version` (`same_effect`; warnings alone differing replace
  the `RegisteredHosts` under the same version); `generation()` advances
  with each new version and the router refreshes every open document when
  it moves (`publish_trigger_transitions`). Reloads are debounced per
  `HostsKey`: `invalidate_paths(paths, now)` matches by path only
  (`HostDependencies::touches`, no I/O on the router thread) and sets the
  scope's `due = now + settle` and bumps its `generation`; `schedule_all`
  does the same for the save fallback (`invalidate_unwatched_inputs`);
  `invalidate_all` is immediate (`stale`). `expire(now)` turns a passed
  deadline into `stale`; `needs_load` (cold or stale) gates `begin` and
  `registry_need`, so a dirty scope serves its installed view and queues
  nothing. `install(prepared, now)` drops a result whose generation (or
  seq) is older than the scope's, and a warm result a concurrent change
  touched re-arms the deadline instead; a touched cold result installs
  nothing (`Scope::installed` is `None`, so `lookup` is `None`: `md`
  selection and a hosts-version-0 YAML contract key) and keeps only its
  deps to watch and re-arm from. The router arms
  `crossbeam_channel::after` on `next_host_reload()` and calls
  `start_due_host_reloads` (`take_due_host_reloads`, then a workspace
  pass and `refresh_all_diagnostics`) before every message, so a test's
  `ManualClock` advance takes effect on its next round trip. The window is
  `hosts::REGISTRATION_SETTLE` (300 ms, from the measured publish);
  `HostRegistrations::default()`/`OverlayState` use zero, the server sets
  `StartupHooks::registration_settle` or the constant, and `LspFixture`
  defaults to zero except `start_with_registration_settle`.
  `work_counters::host_loads()` counts loads. Deps are BLAKE3 hashes (`content_hash`,
  taken from `ConfigSnapshot::dependencies` except the `RepositoryHead`
  revision, read otherwise) of the config files present or absent, every
  `profile.dependencies()` path, a refused entry's probed manifest
  locations (`LoadedRegistrations::watches`), and the repository's
  `HEAD` plus the branch ref it names (`slot_jobs::head_files`, watched by
  path through the slot registration, never by folder);
  `invalidate_trigger_inputs`/`invalidate_all_trigger_registries` also
  invalidate it (`invalidate_host_inputs`, `invalidate_all_hosts`,
  `host_watch_folders`, `host_head_paths`, `host_dependencies`,
  `host_registration_diagnostics`, `host_config_notices` are the direct
  API). `OverlayCache::schema_for` folds the version into the
  schema key (so `AnalysisIdentity::schema_key`), passes the hosts to
  `schema::assemble` (`with_registered_hosts`), and computes
  `HostView::select` once, cached on `CachedSchema` and carried as
  `DocumentOverlay::host`. `select` keeps
  `prompt_completion::registered_prompt_mode(&Selected)` as
  `HostView::prompt_mode` before the matched triggers are dropped; for a
  `Some` mode the Markdown frontmatter pass replaces the generic verdict
  with `validate_passive_prompt`'s launch report
  (`diagnostics/required_property.rs`, `ProblemGrading::Prompt`: a root
  missing key, always an eager input there, is a warning in either mode) and
  publishes each completion finding as `output/required-property` through
  `document_events::project` + `RequiredPropertyFinding::classify`, at the
  `$schema` key (`required_property::declaration_site`: a referenced file's
  declaration as related information on the `$schema` reference; a baseline
  or trigger declaration on the frontmatter mapping; nothing published while
  the overlay is stale);
  tests `claudine_schema_discovery::required_property::*`,
  `registered_error_codes::required_property::*`. Every provider reads `DocumentContext::host_view()`
  (`LifecycleHost::for_document`, `dsl::host_catalogs`,
  `dsl::enter_host_functions`); a document without an overlay view gets
  `DocumentContext::host`, which the router fills from
  `OverlayState::unframed_host` (the same `HostView::select` over an empty
  frontmatter under the installed hosts, cached per path; `md` while none
  are installed and for YAML). A `DocumentContext` built outside a server
  (`host: None`) gets the `md` view. Selection
  warnings and `lifecycle/unknown` are published on the document by
  `diagnostics/frontmatter.rs::host_diagnostics`; configuration-level ones
  (`HostRegistrations::diagnostics`) on the file each names by
  `router.rs::publish_registration_files` (merged into an open file's
  refresh and `closed_file_diagnostics`). A `RegistrationDiagnostic`'s
  `column` counts characters; `registration_range` encodes its kept
  `line_prefix` (`config::load::SourcePosition`, filled wherever the loader
  locates a problem in text it read) with `PositionEncoding::units`, never
  `column - 1`, and nothing is read at publication. The router shows
  `host_config_notices` (`dm.config.missing` once per session,
  `dm.config.migration` once per file) as `window/showMessage`
  (`Router::show_config_notices`). Tests:
  `tests/l1/registered_host_views.rs` (host fixtures by `#[path]`),
  `tests/l1/host_registration_watches.rs`,
  `tests/l1/registration_reload_scheduling.rs` (the settle window on a
  `ManualClock`).
- Lifecycle stacks: `overlay/event_views.rs::LifecycleHost::for_document`
  reads the selected view's lifecycle: the registered profile's
  (`lifecycle::host_profile::HostLifecycleProfile`), else `md_host`; no
  schema-root catalog or artifact is ever read. Its registry's
  `resolve_key` (never a hand list) maps a root key to a `StackEvent`
  (event plus registry) and gives every `{{ … }}` span, `when` condition, and
  expression-typed value inside that stack the event's registry
  `BindingView`; `diagnostics/frontmatter.rs::GuardedStackCalls` parses with
  the host's parse options and calls the library's one walk,
  `lifecycle_call_checks`, with the host's registry, for stack spans and
  expression-typed stack values alike. `LifecycleHost::nested` adds the
  stacks of nested sequence/group containers: an event-named key deeper in the
  document counts only when its schema type holds lifecycle actions
  (`ShapeMemo::holds_lifecycle_actions`), so a user key named `failure` is
  data; `stack_site` gives a path's event and stack depth, and no
  consumer matches a root key itself. `refused_shell_reads` reports a read the
  runtime refuses in preflight shell text (`preflight_shell_locations`) as
  `expression/not-allowed` instead of call-checking it. An unusable artifact refuses the
  registration, so the stacks are md's. A combined diagnostics pass
  (`ProviderRegistry::diagnostics`) reads the host once, in its own panic
  boundary, for the frontmatter provider (the DSL provider no longer reads
  it); a panic there drops only that provider's diagnostics.
  Standalone `diagnostics(ctx)`, hover, and completion read the same view. DMLS never depends on a host crate; `md_host::` appears only in
  `event_views.rs` (the fallback and its tests). Completion offers only the
  globals the event may read; `err` where the event has none is
  `interpolate/not-allowed` (the view's reason, never `fm.err`).
  Registered host globals (`seq`, `loop`, `group`) are `ExecutionDependent` in
  every view (`validation_view`). `current.<member>` completion and hover
  read the selected host's catalog (`overlay/expressions.rs::
  current_member_candidates`/`current_member_hover`, `call_check::host_catalog`,
  else `GlobalCatalog::darkmatter()`); go-to-definition
  (`providers/dsl.rs::expression_member_definition`: `current_member_definition`
  or `host_global_definition`) lands an extension or host-global member on
  its key via `RegisteredHostProfile::namespace` (`NamespaceMember::members`,
  key positions from the parsed YAML, block or flow). A member of any of the
  six built-in globals (`built_in_global_definition`) lands where
  `GlobalDeclaration::provenance` says it is authored, only when the
  document's repository holds that file and its LF-normalized bytes equal the
  compiled source.
  Body interpolations and every frontmatter expression site
  (`providers/frontmatter.rs::cursor_expression`: expression-typed values,
  lifecycle stack spans and `when` guards, any string `{{ … }}`) share it.
  Passive: no refresh, no provider. A schema problem's diagnostic carries the
  library's message without the declared description; guidance such as
  "use `start`" on Claudine's `composed` shows in hover only.
- Lifecycle actions written as calls (`- info('x')`, `finalize: stop()`):
  `StackSite::action_slot` marks a stack root or list item (never a whole
  `then:`/`else:`, a key beside `when:`, or `side_effect`) as an
  `ActionSlot`; `scalar_stack_expressions` yields its whole decoded scalar
  (an alias as its target's text, ranged on the alias via
  `ScalarProjection::for_alias`). `diagnostics/frontmatter/action_calls.rs`
  admits each slot with `LifecycleHost::admit_scalar` (the library's
  `scalar_action`, the parser's own verdict under the host's unknown-verb
  policy) and reports `LifecycleError::Call`/`LifecycleUnknownVerb` through
  `document_events::lifecycle` at the failure span projected through the
  scalar; a `shell(…)` operand reading `MdShellAuditBindings` late roots is
  `LateBoundShell`. The resulting `Verdict` gates the expression checks:
  only an admitted call's operands are checked (the outer verb never as a
  function); the surface's outer check is tagged `CallDiagnostic::of_action`
  and classified with `classify_outer_verb_rejection`. Every classified
  call finding withdraws the schema's generic problem at the same
  `instance_path` (`withdraw_schema_problems`). Completion and hover:
  `providers/frontmatter/action_call.rs` (`region` splits name and operands
  by `lex_spanned`; `LifecycleHost::call_verbs` lists verbs; unfinished
  quoted/block values via `unplaced_completion` and
  `decode_scalar_node_prefix`). Tests: `lifecycle_call_form_tests` in both
  modules, `registered_error_codes::lifecycle_call_form`,
  `registered_host_views::lifecycle_call_form`.
- Classified diagnostics and handler authoring: built-in `md` and Claudine
  hosts have closed active inventories from
  `lifecycle::host_profile::builtin_error_codes`; the existing lifecycle
  metadata envelope publishes code and detail names, including Claudine's
  retained `composition.cancelled` context (`group`, `leg`, `cause`). Routine
  context codes narrow exactly and never acquire derived classification fields.
  `overlay/error_codes.rs::KnownCodes` holds the host's
  `user_events::inspection::EventTypeCatalog` (the index preflight uses too)
  and derives no field types of its own: completion, hover, and diagnostics
  for `err`, `err.cause`, and everything below them are
  `KnownCodes::members`/`values` over `record_members`. A code's contract is
  read when a proof first selects it.
  `builtin_error_codes` lends a process-lifetime map per built-in host, and
  `KnownCodes` keeps one `Arc` per host. A manifest's sequence-state `errors`
  type an external host's codes only. Opening, editing, and completing without publishing an event prepare
  no template, and neither does preparing a host's presentation
  (`registered_error_codes::cold_sessions` counts it; take the work snapshot
  before building the fixture, and wait for the presentation before the
  final one). External hosts keep their
  published codes with detail names only (`TypedEventField::is_typed` is
  false: listed, hover says the type is unknown, never diagnosed); a host
  publishing none retains the open list fallback. Never infer shared classification semantics for a foreign code.
  A `Proof` concerns one record: the error, its immediate cause, or a
  cancellation's `detail.cause` (a `Subject` is that record's path). Equality on `code` selects
  precisely that code; equality on `type`, `subtype`, and `kind` intersects
  reachable active codes. Only true conjunctions, ternary then branches, and
  enclosing `when` guards establish proofs; a fact is retyped when a later
  conjunct proves its record, so conjunct order does not matter in the then
  branch. A shared member keeps only the rules every definition states
  (`inspection.rs::shared_definition`). A partial guard offers the
  compatible fields common to every reachable template; each record narrows
  independently. Bracket keys and parenthesized chains select like dotted
  members. `event_value_completions` offers the values of any compared member
  that lists them; `detail_field_completions` uses the proofs. With no proof, built-in
  `err.detail` remains open without class-specific suggestions. Invalid code
  literals, values a member cannot have, and guarded detail members publish
  `expression/unknown`, whose `detail.reason` is `unknown_error_code`,
  `unknown_event_value`, or `undeclared_event_member`.
  An event template types `err.cause` by a guard from Claudine's index
  (`dsl.rs::with_site_scope`, `DeclaredTypes::with_template_causes`).
  Internal checker identities continue selecting typed quick fixes. The LSP
  publisher replaces their public code with the retained occurrence's active
  classification and keeps `data.user_event` as the finished record. The
  diagnostic's compact message, severity, ranges, related positions, and action
  payloads remain intact. Hover reuses the snapshot's occurrence through
  `LogEntry` and `ClientProfile::user_event_hover`, honoring Markdown/plain
  negotiation without evaluating the document or recapturing time. Code-action
  requests match the current typed diagnostic by range, active code, and supplied
  data before invoking the existing adapter. Pending schema resolution and
  incomplete host analysis metadata remain routine notices. Frontmatter shell
  ternaries retain `ShellPiece::Condition` when projecting member findings;
  their predicate uses `condition/undefined-untyped`, while value branches use
  `interpolate/undefined-untyped`, regardless of YAML scalar quoting. Collection
  findings use the shared `ExpressionSite::is_predicate()` and its typed
  `CollectionKind`; a positional filter callback is a predicate, a map callback
  is a value. Do not rescan directive headers to recover that distinction.
  Tests: `registered_error_codes`, `lifecycle_list_errors`,
  `user_event_occurrences`, and `document_user_events` in `tests/l1/`;
  prefix/child intersection and foreign-code guards in `overlay::error_codes`.
  Public guide: `darkmatter/docs/topics/lifecycle/host-artifact.md`.
- Matching trigger payloads feed completion and hover as well as
  diagnostics. The editor's property shape is
  `EffectiveSchema::property_shape` (base → extensions → matching trigger
  payloads in registry order → authored `$schema`, whole top-level property
  replacement, as validation merges); `providers/frontmatter.rs::known_shape`
  (through the snapshot's `FrontmatterAnalysis::root`, assembled once per
  snapshot) and `overlay/schema.rs::effective_shape` both call it.
- **Shared frontmatter analysis.** `overlay/analysis.rs::FrontmatterAnalysis`
  is one snapshot's shared schema state, kept per URI in `OverlayCache` and
  handed as the same `Arc` to every `DocumentOverlay` (`overlay.analysis`)
  while its `AnalysisIdentity` matches: buffer revision (threaded from the
  router as `for_document_timed`'s `revision`), text hash, stale-tree state,
  the schema-cache key, and the bundle and named-type `Arc`s by identity (an
  imported-schema change reassembles the bundle, so it replaces the
  snapshot). `forget` drops it. It holds the effective root, merged views of
  several union arms, arm discriminant JSON, and synthesized array-item
  definitions, keyed by schema-node address (a merged copy of a single arm's
  property keeps its source's identity, so recursive depths converge). Never
  key it by instance path. `ShapeMemo::new(ctx, crossing)` is the per-pass
  instance-path memo over it; `memo.shape` / `memo.def_at` borrow `&'c`
  values from the snapshot and clone nothing. Single admissible arms and
  selected arms are borrowed, never copied. `work_counters` counts the
  constructions (`root_assemblies`, `merged_shapes`, `item_syntheses`) and the
  whole-document walks (`typing_walks`, `scalar_classifications`,
  `stack_walks`).
- **Point versus document typing.** The snapshot also stores each scalar
  entry's `ScalarTyping` (file-typed; expression-typed with its decoded text
  and projection, or undecodable; unresolved misses too) by entry index in its
  own tree. `providers::frontmatter::scalar_typing(ctx, index)` (backed by
  `FrontmatterAnalysis::scalar`) types one entry and never starts the walk;
  `scalar_inventory` / `expression_values` / `nav_targets` read
  `FrontmatterAnalysis::inventory`, built once per snapshot (one
  `typing_walks`) reusing point results. Completion, hover, and definition
  choose the expression under the cursor through one selection,
  `providers/frontmatter/cursor_expression.rs::select`: the cursor scalar
  (`cursor_scalar`), then point typing (an expression-typed value), else
  `event_views::scalar_stack_expressions` inside a lifecycle stack (loop
  `while`/`until`/`gate[].when` included, `nested_span::is_loop_predicate`),
  else `expressions::scalar_interpolations` for any other string value; a
  fixed `file` value's `{{NAME}}` selects nothing. Each candidate matches the
  cursor through `ScalarProjection::cursor_offset`: the exact map, else the
  `cursor_map` that `decode_scalar_node` gives a folded, literal, or continued
  scalar (kept only when its decoded text equals the parser's). The cursor map
  serves `cursor_offset`/`locate` (cursor matches, hover and semantic-token
  ranges) only; `project`/`encode`, edits, and diagnostics stay exact-only.
  A new cursor request over frontmatter expressions goes through `select`. Only
  diagnostics calls the whole-document `stack_expressions` (which delegates
  per scalar to the same extractor). Never call `expression_values`,
  `nav_targets`, or `stack_expressions` from a cursor request.
  `ExpressionValue` borrows its text and projection from the snapshot.
  Prove reuse and invalidation through fresh overlays from one long-lived
  `OverlayState` and compare each answer with a fresh state's
  (`providers/frontmatter/snapshot_tests.rs`); bounded cold work and
  diagnostics scaling are in `sequence_tests.rs`. A cached schema failure
  refreshes only through the files `overlay/mod.rs::error_dependencies`
  names, so a new `SchemaError` variant that carries an imported file's path
  must be listed there, or repairing that file leaves the failure cached
  until the buffer changes.
- **Work kept across snapshots.** Every edit re-assembles the schema, so
  anything keyed by a snapshot's node addresses is rebuilt per edit. The two
  costs that are megabytes on recursive lifecycle types live instead in
  `analysis::CrossSnapshotSchema` (one per `OverlayState`, reached through
  `FrontmatterAnalysis::shared()`), keyed by content: union-item matchers
  (`shared().accepts(atom, definitions, value)`, keyed by the library's
  `alternative_fingerprint`; never call `alternative_accepts_in` per request,
  which lowers and validator-hashes the whole alternative each time) and
  synthesized array-item definitions (keyed by a `Debug`-stream fingerprint
  of the item atoms; the snapshot holds an `Arc`, so its address identity
  stays valid). Bounded at 256 per kind. A fingerprint must cover exactly the
  inputs the build reads: the item-definition key deliberately covers only
  the atoms, because walking every reachable definition would open types the
  cursor path never reaches (`recursive_schema_editor` laziness test).
  Other per-request costs to avoid in hover: parsing the frontmatter
  `$schema` declaration (`AuthoredDeclaration::frontmatter_at` parses only
  for an offset inside it). The A3 bench (`benches/pipeline_work_a3.rs`,
  `A3_PROVIDER_BREAKDOWN=1` per provider) is the allocation evidence; hovers
  measured about 59 KB (verb) and 105 KB (expression) after this work.
  Trigger payload
  shapes are retained at registry-scan time (`ResolvedPayload::shape`);
  `EffectiveSchema::simplified` stays the authored `$schema` alone, which is
  what "authored parameters" consumers (expression property-name completion,
  Claudine's prompt parameters) read. DMLS reads triggers from disk only; it
  registers no embedded bundle.
- Workspace dependency tracking for referenced schemas and documents.
- `::file` / `::url` `interpolate=` (`overlay/directives.rs`,
  `providers/dsl.rs`): key and `true`/`false` value completion come from
  `option_keys`/`option_values` (`::code` lists neither, so it gets the
  unknown-option warning); `directive_hover` returns
  `INTERPOLATE_OPTION_HOVER` (the author-ruled sentence, keep it verbatim)
  before the directive hover when the cursor is on the option; and
  `invalid_interpolate_options` reports `directive/invalid-option`
  through the library's `parse_interpolate_value` (quoting read from the
  raw value span; a missing value at the key; a value holding an
  expression, found by `ExpressionFinder::find_all_plain` as for directive
  targets, is skipped because composition evaluates it first). The setting belongs to one
  inclusion, so nothing changes how an open child is analyzed
  (`tests/l1/file_interpolate_option.rs` pins that).
- Recursive named types: every DMLS walk of a `PropertyDef` opens a
  `TypeExpr::Ref` through `providers::frontmatter::definitions(ctx)`, the
  bundle's `DefinitionLookup` (`overlay/schema.rs`: the effective schema's
  tables, then `SchemaBundle::extension_definitions`), with
  `query::resolved_alternatives` / `alternatives_for_def_in` /
  `alternative_accepts_in`; never `flattened_alternatives` or a table-less
  `alternative_accepts` on a shape that can hold a `Ref`. One definition per
  path step; `work_counters::record_definition_lookups`/`definition_lookups`
  record lookups for laziness tests (`tests/l1/recursive_schema_editor.rs`).
  `NonDescendingCycle` failures record every cycle file as a dependency
  (`overlay/mod.rs::error_dependencies`).

Completion and validation must call the same schema-arm selection and parser
authorities. A completion-only reconstruction is drift.

Frontmatter `$( … )` suffixes follow the same rule: completion, hover, and the
`shell/malformed` diagnostic (`providers/dsl.rs`) read the library's
`FRONTMATTER_SHELL_SUFFIXES`, `describe_suffix`, and
`parse_frontmatter_shell_suffixes`, the grammar `md compose` parses with.
`frontmatter_shell_values` strips a quoted scalar's quotes before parsing,
because the YAML span includes them.

A shell command's policy verdict (`overlay/shell.rs`) is passive: the built-in
blacklist denies (`builtin_refusal`, the only input of the
`shell/not-approved/rejected` diagnostic); otherwise `verdict` reads the
document's `permissions.shell-commands`, loaded with
`slots::session::load_passively` (user file, plus the repository's HEAD and
working copy, committed tree discovered), and approves only when every segment
is pre-approved with no `!` match. Invalid permissions are `Unknown`, never
approved. DMLS never prompts, saves, or runs a command; `shell.policy_path` is
retired (`config::RETIRED_SHELL_POLICY_PATH` warns, file or editor settings).
Tests: `tests/l1/shell_permission_classification.rs`.

## Schema slots

User-facing contract: `darkmatter/docs/topics/schemas/schema-slots.md#in-the-editor`.
Code: `dmls/src/slot_jobs.rs`, `overlay/mod.rs::schema_for`,
`diagnostics/slots.rs`, `router.rs` (`after_message`, `execute_command`).

- A template is resolved **only** on the `dmls-slots` worker thread
  (`spawn_slot_worker`), never on the registry lane and never on a request.
  Each job builds a fresh `SlotSession::for_context` (Full mode, **no**
  handler, in-memory once grants, `with_cancel`, `with_slot_limits(DMLS_SLOT_LIMITS)`)
  and runs `overlay::resolve_slot_templates` inside `buffers::with`. Its
  session captures a slot's `Repo`/`Network`/`Agent` observation from
  `job.context` on the worker when the slot first calls `package()`,
  `ipv4()`, `has_agentic_cli()`, … (`schema_slots_editor::captured_functions`).
- Requests serve the installed session through `schema::SlotUse::Pins`
  (`DarkmatterSchemas::with_slot_pins_only`): no evaluation, no read a slot
  names. `tests/l1/no_side_effects.rs` pins this with the
  `Work::SlotResolution` counter.
- `SlotSnapshots` (on `OverlayState::slots()`) holds per document the
  installed session, its failure, its reads (with `stat`), `stale`, and the
  in-flight `seq`. `schema_for` records demands (pins missed and not already
  resolved for this base key, or stale); the router drains them after every
  message (`dispatch_slot_jobs`); `install` drops an older `seq` or a canceled
  job. A pins miss with an installed failure keeps showing that failure.
  An installed slot **failure** still serves the template's literal parts:
  `schema_for` runs one passive `assemble(.., SlotUse::None)` to recover
  `template_shape`/`template` (the failed session's error carries no
  `PendingSchema`). The view's `generation` is part of the schema cache key.
- Invalidation: `note_schema_buffer` (open/change/close of any path),
  watched changes, saves (`recheck_stats` in `ServerRescan` or the schema
  watch fallback), grants, `dmls.refreshSchemaSlots`, and
  `didChangeConfiguration` (`invalidate_all`). Every on-disk change goes
  through `ServerState::slot_inputs_changed`, which also invalidates every
  entry for a `.darkmatter.yaml` (no resolution records having read its
  permissions) and feeds the symbol scopes below. Watches: one `RelativePattern`
  per recorded path (`slot_watch_registration`, id
  `dmls-schema-slot-watchers`), plus `.git/index` and `HEAD` whenever the
  document is in a repository (`slot_jobs::slot_reads`): a refused read is
  never observed, yet committing a repository `permissions` entry can admit
  it.
- Diagnostics: `slots::failure_diagnostics` ranges a slot written in the
  document at the record's own `span` (the library projects it into the
  document through every YAML carrier), only when
  `report_diagnostics::template_slot_text` says the resolution read the
  buffer's current text; otherwise at the `$schema` value. `slot_approval_required`
  carries `data.choices` that `code_actions::grant_slot_read_actions` turns
  into `Command` quick fixes (`dmls.grantSlotRead`). Completion reads
  `SlotStatus::template_shape` (literal members of `Constraint::Dynamic`)
  until a snapshot serves.
- Template types (`TypeExpr::Slot`, a property whose whole type is a slot)
  are pending in that literal shape: `providers/frontmatter.rs` reads
  presence through `PropertyDef::requiredness()` (never `is_required`, which
  would trust a `(required)` suffix), so key completion's detail is
  `TYPE_PENDING`; `schema_hover_details` hands a pending definition to
  `pending_hover_details` (no Required/values/default; union arms listed);
  `def_value_completions` skips pending atoms; `suggestion_completions`
  returns `None` when no arm has `suggest(...)`, because
  `suggestions_for_def` answers a pending type with an empty pending query
  that would otherwise hide static arms. Worker and watches needed no
  change: returned imports are `Observation`s (`slot_reads`). Tests:
  `schema_slots_editor::template_types`, `slot_jobs::tests::a_template_type_job_*`.
- Stale/pending status: `providers/frontmatter.rs::slot_note` is the one
  source of the note. Every response projected from the served schema
  carries it: `frontmatter::completion` appends it to each ordinary
  candidate's `detail` (`with_slot_notes`, at the boundary every builder
  feeds, never inside one), frontmatter hover and the schema-reading DSL
  hovers (`{{ … }}`, collection openers, a `::shell` hole) through
  `with_slot_marker`, and an "Add required key" fix that scaffolds a
  literal through its title. Schema-authoring candidates (type keywords,
  constraints) come from the grammar and stay undecorated. Pinned by
  `schema_slots_editor::stale_responses`.
- Test seams: `StartupHooks::slot_gate`, `LspFixture::start_with_slot_gate`,
  `release_slot_job`, `wait_for_slot_prepared`, and the
  `StartupEvent::{SlotJobQueued, SlotPreparing, SlotPrepared}` events. Tests:
  `tests/l1/schema_slots_editor.rs`, `slot_jobs::tests`.
- Symbol queries (`get_symbols`/`find_symbol`/`get_public_symbols`): a job
  runs its session `with_symbol_reading(SymbolReading::stored_only(generation))`,
  so a slot answers from its scope's last publication and never lists,
  reads, or analyzes; the
  generation is `SlotSnapshots`' symbol generation captured at `demand_with`
  and is part of `slots/cache.rs::resolution_key` and the `SymbolMemo` key.
  Every such answer (unless no root of the scope may be listed) leaves a
  `SymbolRefresh` on the job's
  `DataRuntime` (`take_symbol_refreshes` → `SlotResult::slot_symbols` after
  the slots, `property_symbols` after the observation).
  `symbol_jobs::SymbolRefreshes` decides which run, per `SymbolRefreshKey`
  (checkout, selection, database): a scope is `Unverified`, `Running`, or
  `Verified`, and a request for a verified one queues nothing. Each
  document's latest refresh is kept as its claim (per `Part`), so
  `source_changed` (watched changes and saves; source files, `Cargo.toml`,
  `.gitignore`, directories below the scope's roots) reruns the scope without
  a slot job; a change while running reruns it once at `finish`. A failed,
  canceled, or `RefreshOutcome::unstored` refresh waits for the next request
  or change. Files one claim's refresh was refused are captured by another
  claim that admits them (`SymbolRefresh::admits_any`, judged once per
  claim). `documents_stale` withdraws the refreshes of documents whose inputs
  changed, `clear` drops everything (a grant, the refresh command, the
  configuration, a `.darkmatter.yaml`), `forget` a closed document's claims;
  a scope with no claim goes. `sync_slot_watches` registers one recursive
  source pattern per outermost scope root (`symbol_inputs`) in the slot
  registration; a client without watches gets `saved_unwatched` on each save.
  An open buffer's unsaved text is not a source change: a capture reads disk.
  Jobs run on the `dmls-symbols` worker (`spawn_symbol_worker`, cancel flag
  per job). A
  refresh whose `RefreshOutcome::published` is true is announced
  (`Internal::SymbolsRefreshed` →
  `SlotSnapshots::publish_symbols`: bump the generation, then
  `invalidate_paths` over its `roots`, so only documents whose slots recorded
  a listing of one go stale and are re-demanded through `request_affected`);
  one that confirmed the scope unchanged, failed, or was canceled announces
  nothing. The source files behind an answer are `ObservationKind::Indexed`
  observations, which get no file watch of their own. An additive registered
  layer that degraded to no suggestions (`SchemaLayers::withheld`) demands a
  job by itself in `schema_for`; without that a document whose only template
  is Claudine's `blast-radius` member would never be resolved. Seams:
  `StartupHooks::symbol_gate`, `LspFixture::{start_with_symbol_gate,
  release_symbol_refresh, wait_for_symbols_refreshed}`,
  `StartupEvent::{SymbolRefreshQueued, SymbolRefreshing, SymbolsRefreshed}`.
  Tests: `tests/l1/symbol_suggestions.rs`, `symbol_jobs::tests` (the
  state machine over a fake `Refresh`), `slot_jobs::tests::a_published_symbol_refresh_*`.

### Property observation (uncontracted `load_data`)

The same worker observes whole-value top-level properties whose expression
holds a `load_data` with an omitted, `null`, or computed `as`
(`observe::observes_property`); the schema need not be a template.
User-facing behavior is in `darkmatter/docs/topics/schemas/schema-slots.md`
("Observed properties"), the transport-cache side in
`darkmatter/docs/topics/caching.md` ("Editor reads"), and per surface in
`darkmatter/dmls/docs/{diagnostics,autocomplete,hover}.md`.

- Demand: `overlay/properties.rs::{located_sites, sites_to_observe}` feed
  `SlotSnapshots::demand_with`, which keeps the slot demand separate: a
  property-only job assembles over the installed pins (`SlotUse::Pins`) or
  `SlotUse::None`, never resolves slots, and carries the installed session
  forward. `resolve_slot_templates` returns the `SchemaBundle` and takes the
  request side's `registered_hosts`.
- Evaluation is the library's `SlotSession::observe_properties`
  (`schemas/slots/observe.rs`): one `DataRuntime` and one budget per pass,
  `ResolutionContext.editor` set (only there). Nothing is admitted up
  front: the evaluator admits each call when it reaches it
  (`editor_reads::admit_call`, from `evaluate_function` and
  `evaluate_callback_function`, before arguments run), and the pass's
  `PassLookup` resolves bare names, `fm`, `ctx`, `current`, and unbound
  `local` on demand, evaluating a dependency property the first time a
  reached read names it (`Cycle` when it is already evaluating). An unused
  branch, fallback, `try` recovery, or callback body therefore decides
  nothing; never reintroduce a syntactic pre-scan for this path. The passive
  call check stays separate and still rejects a call that can never bind in
  any branch. Editor reads
  (`compose/expression/editor_reads.rs`) authorize each candidate before it
  is probed (lexical precheck, then `decide_without_asking`), read remotes
  only from a fresh transport-cache entry (`cache_only` +
  `cached_text_bounded`, never a fetch or write), and turn anything refused
  or unavailable into the nonrecoverable `ExpressionError::ObservationPending`;
  only an admitted clean miss is the ordinary (recoverable) NotFound.
- Verdicts come from `EffectiveSchema::validate_observed_frontmatter`
  (`schemas/observed.rs`) on a copy; eager file checks run inside
  `simplified_schema::validate::with_unverified_file_checks` and such
  properties defer.
- Install: an input generation plus a changed-path log drops a result
  dispatched before a change to something it read (`InstallOutcome::Outdated`,
  requeued); read paths are re-stat'ed at install; a remote expiry becomes a
  router deadline (`Clock::pair`, waited as `after(deadline − now)` so a
  `ManualClock` drives it) and is checked on access. A stale or refreshing
  entry withholds its `PropertyView` and every diagnostic projected from it.
- Sequence predictions capture `sequence_states::Finding.event` at their
  typed verdict. `observed::sequence_diagnostic` reuses that occurrence on the
  primary and referring buffers; authored-only findings reuse the versioned
  analysis cache. `sequence/missing` sends `detail.reason: markdown_sequence_without_action`,
  and `sequence/not-allowed` sends `markdown_row_action`,
  `markdown_row_option`, or `list_not_runnable` (with the `document`,
  `source`, `property`, `row`, and `name` facts the
  `dmls.sequence_states` producer contract claims). Passive certainty is false; unknown row/name facts are
  omitted while the native `data.detail` payload remains unchanged.
- Projection: `diagnostics/observed.rs::property_diagnostics` (destination
  verdicts with `relatedInformation` and
  `data.user_event.detail.data_location` through
  `report_diagnostics::data_locations`. `data.data_location` remains
  editor protocol metadata. The projection reports `Missing` as a
  `expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/not-allowed`, `expression/unknown` warning; `Failed` deduplicated against
  passive call diagnostics). Observed shapes (`Shape::observed`,
  `DeclaredTypes::{with_observed, with_observed_calls}`; per-call facts are
  `PropertyObservation.calls`, matched by the span-free call) feed completion
  and hover only, never undeclared-member diagnostics. A headerless
  uncontracted read is an executed fact, never a syntax scan: `load_data`
  notes it from its bound options (`editor_reads::note_read_mode`, taken by
  `evaluate_expr` for the same node) into `ObservedCall::headerless_uncontracted`
  and, through reads of other properties, `PropertyObservation::headerless_uncontracted`.
  Such a property gets no verdict or shape (hover still previews its raw
  value through `PropertyView::value`), and `observed_call_shapes` types such
  a call `unknown[][]`, never from its cells.
- Test seams: `LspFixture::start_with_slot_options` (gate, cache root,
  `ManualClock`), the lib feature `cache-test-hooks`
  (`compose::cache_test_hooks::seed_remote_entry`, enabled only by DMLS's
  dev-dependency). Tests: `tests/l1/typed_load_data_editor.rs`,
  `lib/tests/l1/{editor_observation,observed_validation}.rs`.

## Whole YAML documents

User docs: `docs/topics/schemas/dmls-schema-support.md#yaml-documents`,
`docs/lsp/indexing.md#yaml-document-kinds`.

- Routing is `overlay::is_yaml_path` (ASCII case-insensitive `yaml`/`yml`),
  the one test every YAML decision reads (overlay, `registry_demand`,
  `workspace/discover.rs`, `registry.rs` invalidation, `didSave`); the watch
  globs are `workspace::watch::{YAML_GLOB, YML_GLOB}` (bracketed, so a
  `globset` guard test pins them to `is_yaml_path`). A YAML path never
  enters the Markdown frontmatter path: a leading `---` is a YAML marker.
- The `KindRegistry` lives in the YAML document's own trigger-registry
  `Scope` (`Scope.kinds: Option<InstalledKinds>`; plan rule 26 called it
  `OverlayCache.kind_registries`), built in `Preparation::run` on the
  registry worker for `is_yaml_path` documents only, from the same
  `RootContents` through `BufferedRoots` (open buffers win, and an open
  buffer directly inside a searched root is listed before it is saved),
  inside `simplified_schema::resolve::buffers::with(&TriggerRegistries::source_buffers())`
  so definitions' imports read open buffers too (the library seam: every
  resolver read and `select_schema_file` probe consults the thread's
  snapshot; never add a DMLS-side read path). Invalidation is the trigger
  scope's, plus `TriggerRegistries::set_buffer` from
  `didOpen`/`didChange`/`didClose` (`ServerState::note_schema_buffer`: every
  buffer, whatever its extension, since what a slot or import reads is known
  only once it runs; never filter it by extension), which
  marks stale scopes whose `deps.kind_sources` (root files and imports) read
  that file with other text, and, for a path never read, kind scopes it
  could join (`joins_kind_sources`: directly inside a searched or absent
  root, or a searched candidate). An absent root whose folder does not exist
  is listed through `SchemaRootSource::absent_root_files` (default none;
  `BufferedRoots` lists its buffers there), so an editor-only
  `schemas/roster.yaml` claims before `schemas/` exists. The registry is
  `KindRegistry::build(…, RegistryScope::WithRoots, darkmatter::markdown::schemas::kind_host())`
  (`overlay/registry.rs`); outside a workspace folder it is
  `darkmatter::markdown::schemas::shipped_kind_registry()`.
  `SourceBuffers` is `Send + Sync`: carry the snapshot to whichever thread
  prepares.
- Every file-reading step of a YAML document runs in `overlay/yaml_contract.rs`
  on the registry worker: `RegistryNeed.yaml: Option<YamlNeed>` (text, context
  generation) makes `run_document` call `OverlayState::prepare_need`
  (registry, then `prepare_yaml_contract`). `ContractJob::run` (inside
  `buffers::with(&TriggerRegistries::source_buffers())` and
  `observed::collect`) calls the library's `prepare_yaml_contract`
  (selection, fallback resolution, compiled validators), the whole
  `YamlContract::validate` only when `checks_read_files()` (`schema`/
  `yaml-schema` kind checks), `SchemaReferenceFacts::select_in`, a
  `kind: schema`/`yaml-schema` document's `resolve_standalone` (its model
  read with `parse_selected_standalone_schema_document` from
  `EffectiveSchema::data_copy`, never admitted again), and, off the kind
  route, the root `$schema`'s `NamedTypeCatalog::build_tolerant`
  (`PreparedYaml::named_types`, served by `yaml_only`). `YamlContracts` keys
  an entry on `declaration_key()` + context identity + generation + kinds
  version (+ text hash only when `kind_checks_read_files()`, and always the
  full text for a callable catalog, `expression-schema`/`mutation-schema`, whose
  whole text is its contract), never on data; begin/run/install mirror the registry's (epoch, seq,
  in-flight changes), and staleness is event-driven (`invalidate_paths`,
  `set_buffer`, `invalidate_all` from the trigger hooks; deps compared by
  buffer-aware hash, probes by presence, a failed entry stale on any change).
  `registry_demand` reports a YAML need when the registry is stale or the
  contract is not fresh for the current key, inside a workspace folder or
  not; its folders join `trigger_watch_folders`.
- Callable catalogs: `prepare_yaml_contract` returns
  `SchemaError::CallableCatalog` for a failed catalog; the worker resolves each
  related file (relative → captured repository root) and captures its text
  (open buffer first) so the dispatch thread reads nothing, and the overlay
  keeps the kind claim (no root `$schema` fallback, no import resolution).
  `diagnostics/yaml_document.rs` publishes one `schema/malformed`
  per failure with `relatedInformation`; `overlay/mod.rs` suppresses the
  envelope's coarser `document_malformed` beside it; `overlay/registry.rs`
  never classifies a catalog in a schema root as a named schema. Tests:
  `tests/l1/yaml_document_catalog_editor.rs`.
- `overlay/yaml_document.rs` (dispatch thread) reads no file: it looks the
  entry up by key (`Pending` when none matches: never an earlier
  declaration's), runs the passive `YamlContract::validate` (or takes the
  worker's validation), and caches in `OverlayCache.yaml_documents` by text,
  revision, context, and entry version. The envelope's YAML standalone
  authoring state comes from `OverlayCache::prepared_standalone`; only a
  non-YAML standalone keeps the synchronous `standalone_named_types`
  (`yaml_document::{hash_files, deps_unchanged, probes_unchanged}`). Thread
  evidence: `work_counters::yaml_preparation_threads()` and
  `darkmatter::work_counters::threads(Work::{YamlContractPreparation,
  YamlKindCheck, StandaloneImportCheck})`
  (`yaml_document_session::a_yaml_documents_contract_is_prepared_and_compiled_off_the_dispatch_thread`,
  `a_data_only_edit_reuses_the_prepared_contract_and_reads_no_schema_file`).
  The `SchemaBundle` is the selected schema alone
  (`YamlValidation::effective()`); `AnalysisIdentity.yaml_document` makes
  `root()` the selected shape (empty without one, never `baseline_root`).
  The tree is `FrontmatterAst::parse_yaml_document(text, kind_route)`:
  on the kind route `schema_entry()` is `None` (data), and
  `whole_document` makes `contains_offset(len)` true.
- A registered YAML kind carries its owning host view on `YamlState.host`,
  selected from `YamlContract::registered()` by the exact definition source,
  never by re-matching Markdown triggers. Local or shipped kind overrides
  carry no registered view. Schema-typed expression completion, hover, and
  definition share the frontmatter provider; registered YAML diagnostics use
  `typed_expression_diagnostics` with the existing YAML validation report.
  The selected schema remains the sole shape judge, and the DSL body provider
  still declines YAML. Tests: `claudine_task_guards`,
  `current_member_diagnostics::sequence_task_guard`.
- `overlay/schema.rs::with_def_at_path` lends `frontmatter_authoring` the
  definition at a key path through a callback, because the definition may
  live in a temporary merge of several inline-object alternatives that lasts
  only as long as the walk: return facts from `read`, never the reference. A
  root or single inline object is borrowed. `providers/frontmatter.rs::def_at_path`
  is a separate lookup that follows only the first inline alternative; do not
  merge the two.
- `for_document_timed` routes YAML first, then attaches the state to the
  envelope overlay (`DocumentOverlay::with_yaml`) or builds `yaml_only`
  (`frontmatter_authoring` from the definition, plus a root-`$schema`
  contract's `suggest(...)` lints (`suggestions::yaml_document_lints`) and
  import catalog). The selected contract is the only judge of a YAML
  document's shape: `envelope_overlay(.., Some(yaml))` classifies only a
  `kind: schema`/`yaml-schema` claim (`selected_standalone_document`, which
  reads the accepted copy, never the compiled envelope), never the informal
  `Pure` envelope, so `description`/`categories`/`types` beside a root
  `$schema` are data and a sibling `types` is no type library (as `md schema
  validate` judges them); and a `schemas/` trigger whose definition judged
  it gets no strict-parser `TriggerError`. The trigger branch runs only for
  text that `claims_trigger_envelope` (a string `kind` naming the envelope,
  or a lexical claim in unparseable text); a null, non-string, or other
  `kind` claims nothing, so `NoSchema`/`Failed`/`Validated` stands alone
  (`yaml_document_editor::an_unclaimed_kind_*`). Non-YAML buffers keep the
  informal classifier. Substrate hover declines inside a root-`$schema`
  contract (`DocumentOverlay::yaml_contract_covers`), as inside a standalone
  region.
- Defaults: a property with a resolved `default(...)`, required or optional,
  is present (no `missing_required`; non-null in expressions when the default
  is a non-null literal, not a `{{ }}` template); hover shows
  `Default: _v_` on the key, a use, and the `$schema` declaration
  (`meta_schema_definition_hover_body`). A refused default (a
  `ConstraintViolation` at a path with no authored node) ranges its inline
  `$schema` declaration, or the `$schema` value, through
  `diagnostics/frontmatter.rs::refused_default_range`; baseline/trigger
  origins keep ordinary ranging. Tests: `tests/l1/required_defaults.rs`.
- Schema diagnostics (`diagnostics/yaml_document.rs`) use the selected YAML
  contract; registered kinds also share the typed-expression passes above.
  `ProblemGrading::YamlDocument` makes `missing_required` and `unknown_key`
  errors in either mode and ranges `KindCheck` by `YamlValidation::byte_range`.
  One publication per problem: `reports_definition_problems` (kind route,
  any problem that is neither a kind check nor a meta-type problem)
  suppresses the envelope's `Standalone { error }`; a `TriggerError` exists
  only for a file that claims the trigger envelope and only while no
  definition judged it; a standalone error or
  `standalone_resolution` suppresses `KindCheck` (the envelope ranges it
  with related info); an envelope error suppresses meta-type problems; a
  root-`$schema` route `Failed` is always the route's
  `schema_prepare_diagnostic` (located through
  `located_inline_failure`, shape errors included). A load failure under a
  claiming envelope keeps the envelope's code.
  `DslProvider` returns nothing for a YAML path.
- Namespace category failures (`yaml_document.rs::category_diagnostic`): a
  `KindCheck` carrying `ValidationEvidence::NamespaceCategory` publishes under
  its registered event (`schema/unknown` `undeclared_category`,
  `schema/conflict` `duplicate_category`, `schema/malformed`
  `blank_category_*`). An entry or annotation this document wrote is ranged
  on its token, with the error's related sites (the `categories:` list, the
  first entry) as related information; an annotation an imported library
  wrote is ranged on this document's `categories:` list, with the library
  annotation as a navigable related location (`category_related` computes the
  other file's range in the client encoding). A shipped source's site (its
  repository-relative virtual path) links only to a checkout copy with the
  compiled text (`workspace::shipped_checkout_copy`, shared with
  `providers/dsl.rs::built_in_location` through
  `DocumentContext::shipped_checkout_copy`), else gets no related entry. A
  host registration refusal whose file is such a path is published by
  `frontmatter::registration_publication` on that copy (searched under
  `RepositoryContexts::repository_roots` and the workspace folders), else on
  its first on-disk related site with the textual location in the message;
  `registration_related` maps related sites the same way. The event itself
  stays at the annotation's site whichever file wrote it (`category_source`,
  the checkout copy when one matches), and its
  excerpt is dropped when that file is another. `reported_problems` never
  lets an envelope error suppress an undeclared category. Lifecycle guards
  get `err.detail.reason`/`category`/`namespace_file` completion and checking
  from the event templates through the generic proof machinery, with no
  category-specific code. An unknown `ctx` member (`ctx.claudine_pid`) has no
  DMLS diagnostic; do not document one.
- Tests: `tests/l1/yaml_document_editor.rs` (in-process `Probe`, one
  `OverlayState` so texts of one URI replace each other),
  `tests/l1/yaml_document_session.rs` (`LspFixture`), and
  `standalone_stdio.rs::yaml_document_diagnostics_reach_a_stdio_client`.
  `LspFixture::take_buffered_diagnostics` takes the **latest** publication
  first (`rposition`): drain with `while take(..).is_some() {}` after
  `wait_for_diagnostics_params`, never `latest = params` in the loop.

## Undeclared properties and unknown functions

`interpolate/undefined-untyped` or `condition/undefined-untyped` is an advisory **Warning** on body
`{{ … }}` and on Expression-typed frontmatter values, with the same code,
severity, and wording `md compose` uses: the property is valid, of unknown
type, and `null` unless supplied at runtime. `expression/unknown`
is an **Error** at both sites, ranged on the name and reported in every
branch, even without frontmatter. It comes from the library's passive
`expression::validate_expression` against `BindingView::baseline()`
(`overlay::expressions::unknown_function_calls`), the check
`validate_prepared` runs for preparation; never add a DMLS-side function list.

- **Expression-typed values.** `providers::frontmatter::expression_values`
  decodes each value with the library's `decode_scalar_node`, the decoder
  composition uses to anchor frontmatter failures, so block (`|`, `>`) and
  multi-line values are parsed as composition evaluates them and warnings land
  on exact identifier ranges. A value is kept only when the decoded text
  equals the parser's `FmEntry::scalar`. Never add a DMLS-side reconstruction.
  `rlsp-yaml-parser` starts a scalar's span after its tag and anchor, so
  tagged and anchored values need nothing extra. An alias value is checked
  against `FmEntry::alias_target` (the last scalar anchor before it) and
  diagnosed inside the anchor's scalar, which DMLS decodes where its own YAML
  tree found it: `FmEntry::alias_target_start` into the library's
  `decode_alias_definition`. Every alias of one definition shares its
  `alias_target` (`Arc<str>`), and `expression_values` decodes and checks each
  distinct start once per call, sharing the `Arc<DecodedScalar>`; a copy or
  decode per alias is O(aliases × length). Never resolve an alias by calling
  `decode_scalar_node` on the `*name` token: that searches the text before
  the alias, once per alias, and made a publication quadratic. The tree also
  sees through an anchor name repeated in a comment or string. The start is
  withheld for an anchor redefined before the alias, and the decoded text may
  disagree; then the `alias_target` text is still analyzed and every
  diagnostic lands on the alias token (`AuthoredExpression::AliasToken`):
  same codes and severities, identical diagnostics collapsed, and no
  quick-fix, since no replacement range exists there. Never skip an
  Expression-typed alias.
  `diagnostics()` computes the expression-value set once per publication and
  hands it to both `schema_problem_diagnostics` and `expression_diagnostics`.
  `distinct_expression_aliases_publish_without_searching_the_document` pins
  both through work counters (the library's `alias_search_work`, behind its
  `work-counters` feature, which dmls enables as a dev-dependency only).
  `many_aliases_of_one_long_expression_share_its_text_and_one_decode` pins the
  shared target (`Arc::ptr_eq`) and one decode (`ALIAS_TARGET_DECODES`).
  `expression_diagnostics` skips a value that is a whole literal token
  (`{{!data:v1:…}}`): it is data, and its encoded bytes cannot anchor a parse
  error (`a_literal_token_is_not_parsed_as_an_expression`).
  `expression_diagnostics` parses and reports each authored expression once,
  so an anchored value and its aliases never double-report; a malformed one
  whose property's union accepts it keeps its parse error for a later alias
  whose property rejects it (`EXPRESSION_DIAGNOSTIC_PARSES`,
  `a_malformed_alias_target_is_parsed_once_and_reported_by_the_rejecting_alias`).
  Hover/completion
  ignore the alias token.
- **Walk.** Diagnostics use the library's
  `expression::static_variable_reads`. It yields every `Variable` with its own
  span, classified by the same `AbsenceScope` rules the runtime uses (fallback
  primary, ternary condition plus its guarded root, direct argument to a
  `| null` parameter of a call that is not another call's argument). Never re-derive those rules in DMLS. The only deliberate
  difference is that the static walk visits both ternary branches.
- **`root_identifier` keeps its one-root contract.** Hover, definition, and
  graph indexing depend on it. Only the two diagnostic providers use the walk.
- **One classification.** `overlay::expressions::is_undeclared_property`
  classifies the first dotted segment through Darkmatter's binding model:
  `BindingView::baseline().names_document_property` (reserved namespaces from
  `reserved_root_descriptors()`, plus the `null` literal). DMLS supplies no
  host descriptors, so Claudine's `err`/`timing`/`group` are undeclared
  properties here, beneath lifecycle keys too, until R7c distributes host
  descriptors. Root names DMLS needs (`ctx` hover/completion, the `fm[...]`
  quick-fix) come from `context_root()`/`document_root()`, which read the same
  catalog. `undeclared_property.rs` fails on any root-name string literal, a
  host-global list, or an evaluation-session type in production `src/`.
  `providers::dsl::KnownRoots` adds frontmatter keys and schema properties. It
  borrows the snapshot's shared `known_shape`, and it is `None` for a
  frontmatter-less document, whose names are never reported undeclared.
- **Dash-separated keys.** A subtraction of only variables (`foo--bar`, `a- b`)
  that contains an undeclared operand, and whose whitespace-free source is a
  top-level key, gets one key-level finding. A literal operand
  (`iteration - 1`) stays arithmetic. A fix is attached only when the edited
  expression reparses with the replacement as one reference to the key: the
  bare key first, then `fm['key']` quoted to avoid the value's YAML quote.
  The fix rides in `Diagnostic.data` as `KeyReferenceFix`. The code action
  reads `data`, or recomputes the producing provider's diagnostics when a
  client drops `data`, and never parses the message.

## Call diagnostics

`expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` (**Error**) and
`expression/arguments/ambiguous`, `expression/arguments/invalid-type`, `expression/arguments/missing`, `expression/arguments/too-many` (**Warning**) show Darkmatter's design-time
argument categories. Darkmatter's library owns every rule, code, severity,
and message: DMLS calls `expression::expression_call_diagnostics(expr,
&TypeScope, strict)` (or `CallCheck::diagnostics` for lifecycle surfaces) and
only ranges each `ExpressionDiagnostic` (`diagnostics/call_check.rs::lsp_diagnostic`,
expected/actual types in `data`). Never add a conversion, union, category, or
severity rule in DMLS; fix the
library's `call_check.rs` instead, so composition's precheck and the editor
keep agreeing. User docs:
[`dmls/docs/diagnostics.md#call-diagnostics`](../../../darkmatter/dmls/docs/diagnostics.md#call-diagnostics).

- **Types.** Every site's `TypeScope` is built over
  `call_check::declared_types(ctx)`: `DeclaredTypes::for_schema` of the
  effective schema (declaration-only), or `DeclaredTypes::for_template` of the
  pending template kept in `SlotStatus.template` while slots are unresolved
  and no snapshot is served, never the
  static-frontmatter layer (which hover's `with_site_scope` uses): a set
  `maybe: 3` does not remove `null`. Enclosing `::block` guards narrow
  through `BodyGuards::scope_at`; ternary and `&&` branches narrow inside the
  library walk.
- **Sites.** `providers/dsl.rs` checks body `{{ … }}` and every directive
  `when=` (false `::block` bodies included); `diagnostics/frontmatter.rs`
  checks expression-typed values, lifecycle stacks and guards, and plain
  frontmatter `{{ … }}` values. Fenced code and `{{{ … }}}` are skipped.
  Composition finds its own expressions (`compose/call_precheck.rs`); the two
  walks must cover the same surfaces.
- **Ranges.** The argument's span, or the call's for arity, ambiguity, or no
  matching overload. The message is the library's `CallFinding.message`.
- **Undeclared members.** `call_check::call_diagnostics` is the one choke
  point: it appends `expression_member_diagnostics` (every branch and callback
  body, independent of `strict`, `data` types `null`) to the call findings, so
  every surface that shows call diagnostics (body spans, `when=`, collection
  gates/callbacks in `providers/collections.rs`, frontmatter `{{ }}` and
  expression-typed values) shows member warnings. Lifecycle stacks use
  `stack_call_diagnostics` (calls only). A top-level frontmatter `$( … )`
  ternary's pieces go through `call_check::member_diagnostics` (members only,
  as composition does not call-check them) from
  `diagnostics/frontmatter.rs::shell_member_diagnostics`, inventoried by the
  library's `FrontmatterShellTernary::member_pieces` (the precheck uses the
  same list, so both skip a piece whose placeholder is outside a string);
  both value branches are checked. Tests: `tests/l1/undeclared_member.rs`.
- **Unknown `current` members.** `call_check::current_member_diagnostics`
  (Darkmatter's `unknown_current_member_diagnostics`, Error,
  `expression/unknown`) is appended by `call_diagnostics`,
  `member_diagnostics`, and `stack_call_diagnostics`, and called by
  `FrontmatterCalls::check_current` on the guarded lifecycle surfaces (whose
  calls `check_diagnostics` reports), so every expression site checks it,
  lifecycle stacks included. The catalog is the site's
  `DeclaredTypes::global_catalog()` (`with_host_catalog`). Tests:
  `tests/l1/current_member_diagnostics.rs` (installed Claudine bundle,
  default Darkmatter, host without the extension).
- **Setting.** `ExpressionsConfig { strict }` in `config/mod.rs`:
  `[expressions] strict` in `.dmls.toml`, `dmls.expressions.strict` from
  `didChangeConfiguration` (DMLS never pulls `workspace/configuration`).
  Same serde validation and layering as `schema.strict`: editor over file
  over default; an invalid merge falls back to the file layer, not the
  previous effective config; a whole-settings `null` clears the overlay. It
  is the only call setting; no function-specific setting exists.
- **Tests.** `tests/l1/expression_call_diagnostics.rs` (worked-example rows
  under both settings, from the file and the editor, reloaded at runtime;
  ranges; verdicts), `tests/l1/call_check_agreement.rs` (a shared corpus
  composed by `md` and diagnosed by DMLS must reject the same documents),
  `config::tests::expressions_strict::*` (the input matrix), and the
  in-source `diagnostics::call_check::tests::diagnostics_never_enter_a_handler`
  (runs on the test thread because test function registration is
  thread-local).

## Rollout chronology

The DMLS stream was delivered in dependency order:

1. Span-aware validation and style diagnostics in the library.
2. Passive standalone schema classification.
3. Server transport and document/workspace state.
4. Schema selection, imports, completion, hover, and diagnostics.
5. Suggestion, literal-discriminant, expression, and meta-schema support.
6. Zed packaging and end-to-end editor integration.

This chronology is historical routing, not a second architecture. Current code
and public types are authoritative if an older phase note disagrees.

## Verification

Use package-scoped DMLS and Zed gates. Protocol behavior needs integration tests
that open real documents through the server's normal request path. Schema or
expression changes also require passive shipped-artifact corpus coverage in the
Darkmatter library, so editor tests are not the only proof of grammar behavior.

- `just test` runs the cross-platform L1 extension manifest and crate-shape
  contract alongside the DMLS protocol suite.
- `tests/l1/repository_contexts.rs` holds the per-repository context
  acceptance tests (one build, every feature, invalidation, failure
  diagnostic, untitled buffers). `LspFixture::start_with_snapshot` supplies
  a test's own `HOME`/environment/`@` roots; the default fixture snapshot uses
  a `HOME` inside the workspace.
- `tests/l1/work_amount.rs` is the performance contract: what one edit, five
  requests, a staged burst, and an unrelated watched change each cost, as
  `work_counters` deltas. A change that makes one fail has brought back
  repeated work; never raise a count to pass.
- `just check-zed` compiles `zed-dmls` for Zed's `wasm32-wasip2` target and
  requires that target to have been provisioned explicitly.
- `just zed-verify` adds Zed's pinned official packager and artifact contract;
  CI runs this as an Ubuntu companion gate, not as L2.
- `just install-dmls` installs the binary and, when Zed's data directory
  exists, stages the extension (with the bundled `extension.wasm`) to a stable
  per-user directory and creates or repairs Zed's `installed/dmls` link.
- `just zed-doctor` diagnoses the host's native binary, stable dev-extension
  registration, manifest, and recent Zed log evidence without launching Zed.

## Map and filter projection

DMLS consumes `collection_blocks::analyze_collection_blocks` and `BodyScopes`
(no second grammar): `providers/collections.rs` and `overlay/collections.rs`
supply semantic tokens (callback, options), hover, completion of locals, and
collection, directive, and expression diagnostics (such as
`collection/untyped-source`, `expression/malformed`, or
`expression/not-allowed`). Untyped
sources are always errors: the editor has no request policy, so the overlay
never waives one and never produces a recovery warning. Not provided: member completion on `person.<field>` of a
local. Editor ranges come from internal spans. Classified events carry
their authored `location` and any iteration frames in `trail`.
## Registered Markdown data kinds

`DarkmatterSchemas::prepare_registered_frontmatter_kind` selects the host's
YAML kind contract when the host also provides a trigger with a sole
required literal match on that kind and the same literal in its payload.
`overlay/schema.rs::assemble` then supplies the complete frontmatter mapping
to `EffectiveSchema::validate_data`, including `$schema`. Other Markdown
documents continue through the baseline, trigger, and document layers.
