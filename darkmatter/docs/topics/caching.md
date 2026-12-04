# Caching

This document describes how Darkmatter's compose pipeline caches work today and
the boundary that decides what may ever reach disk.

## Overview

Darkmatter separates cached artifacts into two categories. Each has its own
cache, and the two never share a store.

| Category | Examples | Where it lives | Governed by |
|---|---|---|---|
| **Semantic-result artifacts** | composed documents, `::file` children, `::code` / `::toc-linking` results, document snapshots, shell output | run-local memory only | `CacheAccessMode`, within one compose run |
| **Transport artifacts** | raw HTTP(S) response bodies | the remote transport cache under an explicit cache root | HTTP validators, response `Cache-Control`, and `RemoteReadConfig` |

> **Semantic results are never persisted.** Until a `ContentPolicy` defines
> when cached content becomes stale, no composed or derived result is read
> from or written to disk. A warm cache cannot
> replay an earlier run's composed output, warnings, runtime context, or
> shell/probe output. The persistent semantic-result implementation was
> deleted, not disabled; see [ContentPolicy](#contentpolicy-prerequisite-for-persisting-semantic-results).

A transport artifact is a lower-level exception. A cache hit returns raw bytes
to the normal composition pipeline, which composes them again under the
current request. It never returns a previously composed document.

## Run-local Cache

The run-local cache (`RunLocalCache`, `markdown/compose/cache/runtime.rs`) is
owned by `PipelineRuntime` and lives for one compose invocation. Cloning it
shares the same maps, so child compose branches see one cache. Its concurrent
`DashMap` maps hold:

- `markdown_documents`: loaded Markdown, keyed by canonical path
- `toc_headings`: TOC heading extraction
- `compose_results`: single-flight slots for composed `::file` children
- `operation_results`: single-flight slots for `::code` and `::toc-linking`

`RunLocalCache` has no file-backed store and cannot acquire one.
`lib/tests/semantic_results_never_persist.rs` fails the build's tests if it
names `FileStore` or `RemoteFetchRuntime`, or if the deleted persistence
symbols reappear.

Local file transclusion stays run-local permanently. A future `ContentPolicy`
does not make it persistable without a new ruling.

### Single-flight behavior

For compose results and operation results:

- The first caller inserts an `InFlight` slot and computes.
- Concurrent callers wait on the same slot. Other cache lookups, including
  nested inclusions of the computing child, can proceed during that wait.
- Successful results are promoted to the slot, and waiters receive the shared
  result.
- A timeout falls back to duplicate computation to reduce Rayon deadlock risk.

This suppresses duplicate work across concurrently evaluated sibling
transclusions, not only repeated sequential work.

### Access mode

`CacheAccessMode` (`ComposeOptions::with_cache_access_mode`) controls run-local
reuse. Nothing it selects is written to disk.

- `Off`: no cache use; every request computes fresh
- `ReadOnly`: read existing entries, never write
- `ReadWrite` (default): read hits, write misses
- `Refresh`: ignore existing entries, recompute, then write fresh results

A dry run (`ComposeOptions::with_dry_run()`) forces `Off` and gives remote
reads no persistent store, so it neither reads nor writes any cache; see
[Dry runs](../inline/preflight-checks.md#dry-runs).

A dry run still reads each source once. Its `PassiveSession` carries
`PassiveObservations`: an in-memory `load_data` memo, one remote-fetch
runtime per fetch policy, and one observation of local files
(`local_reads()`), which holds the bytes of every included document,
`::code` target, `prologue`/`epilogue`, and `$schema` file a pass opened.
A host that checks one invocation in several passes (Claudine's input
check, reference walk, preview, and every task that runs the same prompt)
gives each pass `PassiveSession::sharing_observations()`, so a file or URL
they all read is read once, and every pass judges the same bytes:

```rust
use darkmatter::markdown::compose::ComposeOptions;
use darkmatter::markdown::compose::passive::PassiveSession;

let first = PassiveSession::new();
let check = ComposeOptions::new().with_passive_session(first.clone());
let preview = ComposeOptions::new().with_passive_session(first.sharing_observations());
// `check` and `preview` fetch a URL, and open a file, they both read once.
```

Sharing never widens a read. A runtime is shared only between compositions
whose host policy, `network` setting, and transport settings are identical,
and every read is still judged by its own policy and schema-slot gate before
the shared memo is consulted, so a `deny` pass never receives a body an
`allow` pass fetched. A local file is the same: a schema slot's file-read
grant is checked before the shared bytes are served, and each pass still
evaluates the file with its own values. Only a dry run shares local files;
an ordinary composition reads a file as it is when it reaches it. A dry run that joins a command's existing remote
runtime (`md compose`'s combined report after a reference stop) shares that
runtime's fetches but writes nothing to its transport store.

The passes also share each prepared schema. While a dry run's shared local
reads are the only source of every schema file read on a thread (no read
guard and no editor buffer is in force), an effective schema is prepared
once for each distinct set of inputs: the `$schema` value as written, the
document's file and folder, the request context, the caller origins, the
baseline, and the triggers the document's values match. A later pass, even
with a new `DarkmatterSchemas`, gets that preparation, and judges its own
values with it, so two tasks running `./ask.md` with different `with:`
values share one preparation of `ask.md`'s `$schema` and still get their
own verdicts. A schema holding `{{ … }}` slots depends on its slot
session's values and approvals, so its preparation is never shared. An
ordinary composition shares nothing and prepares every time.

### Run-local keys

A composed `::file` child is keyed on:

```text
compose:{source_id}:{state_hash}:{context_hash}:{options_hash}:{overlay_hash}
```

- `source_id`: `source_id_hash` of the canonicalized source path
- `state_hash`: `effective_state_hash` of the fully merged effective state
- `context_hash`: see [Context hash](#context-hash)
- `options_hash`: see [Options hash](#options-hash)
- `overlay_hash`: the directive's `set` overlay, combined with the options hash

Parent-only cheap transforms are applied after the lookup and stay outside the
key: `exclude`, quotation wrapping, disclosure wrapping, and insertion-context
heading releveling.

`::code` results are keyed on the canonical source plus a variant hash from
[parameter buckets](#parameter-buckets). `::toc-linking` results are keyed on
the canonical source plus its variant options.

`ComposeResult` also records the subtree's context-group closure, so the parent
runtime can `record_context_groups` on a run-local hit.

### Context hash

`context_hash()` hashes the request context a composed source was rendered
from:

- every captured context value, excluding volatile per-second clock fields
  (`now`, `now_utc`, `utc`, `time`, `time_military`, `timestamp`,
  `timestamp_ms`) and volatile system state (`memory_used`, `memory_avail`)
- sorted environment variables

A transcluded child's context is finalized before its key is computed. The
child's referenced `ctx.*` groups are added to the request context first (see
[Context Variables](./state-management/context-variables.md#the-request-context-and-its-authority)),
and the lookup and the write both use that one post-extension hash. When a
child names no group its parent lacks, the parent's phase-wide hash is reused.
Because one request has one context, a run-local hit cannot hide a missing
capture.

### Options hash

`options_hash()` includes only output-affecting compose options, including
enabled operations, failure-behavior flags that alter output,
transclusion allow/deny flags, `code_fallback_language`, cleanup settings,
replace inheritance, one-off replace maps, external state, and set overrides.
It delegates to `ComposeOptions::compose_cache_fingerprint`, which shares one
field classification with the reference-graph options identity.

### Parameter buckets

`markdown/compose/cache/operation.rs` classifies directive parameters into
buckets:

- `conditional`: controls whether the operation runs (`when`)
- `variant`: determines the cached result and participates in the key
- `post`: applied after the lookup (quotation and disclosure wrappers)

For `::code`, the variant bucket holds the effective `replace` behavior and the
inferred language. `::toc-linking` does not use `BlockOptions`; its variant
options (heading levels, cleanup services, keep and reject filters,
`empty_text`) feed `TocLinkingOperation::cache_key_string` directly.

### Shell command memoization

Shell command memoization is a separate run-local cache in
`ShellExpansionRuntime`, not in `RunLocalCache`. The shell family's `no-cache`
spelling (`::shell --no-cache`, `$(<cmd>)::no-cache`,
`::shell-block no_cache=true`) bypasses that memoization only. It is unrelated
to the HTTP `Cache-Control: no-cache` directive described below. See
[Shell Expansion](../inline/shell-expansion.md).

### The `load_data` memo

[`load_data`](./loading-data.md) has its own memory-only memo, held by the
command's `DataRuntime` rather than by `RunLocalCache`. It spans the whole
command, not one compose run: for `md compose`, the reference check,
pre-flight, lifecycle events, and composition share it (see
[Compose Requests](./compose-requests.md#one-data-runtime-per-command)).

It has three layers, each keyed by what changes its answer and nothing more:

```mermaid
flowchart LR
    R["raw source<br/>key: file or URL"] --> P["parsed source<br/>key: raw source + format + delimiter"]
    P --> B["bound result<br/>key: parsed source + contract + header"]
```

| Layer | Holds | Key |
| --- | --- | --- |
| raw source | the text read, with any byte-order mark removed (or a fetched body), or the offset of its first invalid UTF-8 byte | the resolved file (canonical path) or normalized URL |
| parsed source | the parsed document | the raw source, the effective format, and the effective delimiter (CSV and TSV only) |
| bound result | the value converted to `as` | the parsed source, the resolved contract, and the effective header (CSV and TSV only) |

The keys use **effective** values: the `format` option or else the format the
extension names, a delimiter of `,` for CSV and a tab for TSV unless one is
given, and `header: true` unless `false` is given. So calls that spell the
same read differently share every layer: no options, `{}`, `null` options,
`{format: "csv"}` on a `.csv` file, `{delimiter: ","}`, and `{header: true}`
are one entry, and the aliases `yml` and `ndjson` share entries with `yaml`
and `jsonl`. A JSON, YAML, TOML, or JSON5 key carries no delimiter or header,
because those options are refused for such a format before the memo is
consulted.

| Calls over `f.csv` | `reads` | `parses` | `binds` |
| --- | --- | --- | --- |
| `load_data(f, "a[]")` and `load_data(f, "b[]")` | 1 | 1 | 2 |
| `{delimiter: ","}` and `{delimiter: ";"}` | 1 | 2 | 2 |
| `{header: true}` and `{header: false}` over a list-row contract | 1 | 1 | 2 |
| `{format: "csv"}` and `{format: "tsv"}` | 1 | 2 | 2 |

`DataRuntime::stats()` counts the work: `reads` is raw loaders run (a file
read or a fetched body taken), `parses` documents parsed, `binds` contracts
validated, and `source_hits` and `bind_hits` the parse and bind lookups the
memo answered. A raw lookup the memo answers counts nothing, so raw reuse
shows as `reads` staying flat. A relative named import in `as` is keyed by
the schema file it resolves to, not by its text.

Each entry is single-flight: concurrent calls for one key wait for the first
caller's result. A typed failure (malformed data, a contract mismatch) is
kept too, under its own key and without a call-site location, so every call
that reuses it reports its own document and line, and a failure under one
format, delimiter, or header choice never answers a call with another. A
result that only means "not possible yet" is never kept, so a later call
tries again.

A [`try`](./darkmatter-expressions.md#recovering-from-read-failures) around a
call does not change what the memo holds: it keeps the source's own result or
failure under the keys above, never the fallback. So after
`try(load_data("bad.yaml", "string[]"), [])`, a later unguarded call on
`bad.yaml` fails from the memo, and a second `try` with a different fallback
gets its own fallback, not the first one's. A read deferred by a discovery
pass, such as a URL the reference check cannot fetch, is not kept as a
failure. Emptying the memo works as described below.

Every call is observed in the command's
[observation log](./compose-requests.md#observations), with the hash of the
bytes its raw source holds, whichever layer answered it. A call inside a
schema slot passes the slot's read gate before any layer is consulted, so a
file a document already loaded is never handed to an unapproved slot.

The memo holds in **every** `CacheAccessMode`, `Off` and `Refresh` included.
Those modes govern the composed-result cache above; repeating a read within
one command answers no question, so a file is still read once.

The memo is emptied, together with its prepared contracts, after every
executed command attempt (a frontmatter `$( … )`, a `::shell` line, a shell
block, or a lifecycle shell step, whether it succeeded or failed) and after
every lifecycle side effect that ran (`append_line`, `append_jsonl`,
`ensure_file`, `ensure_dir`, the frontmatter mutations, and `http_post`,
whether it succeeded or failed) and after every lifecycle `edit` that created
its file or launched an editor, before the next expression evaluates. A
lifecycle step that did not run, such as one its `when:` guard turned off,
leaves the memo alone. A shell command answered from
shell command memoization ran nothing and leaves the memo alone. Emptying the
memo clears all three layers at once and advances the memo generation once;
it never removes an entry from the command's read set. A load already in
flight when the memo is emptied finishes for its own caller but is not kept
for later ones. A body read that follows a command is evaluated only after
that command ran, so it reads the file again rather than keeping a value from
before the command (see
[Reads after a command](../darkmatter-compose-pipeline.md#reads-after-a-command)).

The memo persists nothing and does not replace the transport cache. A URL's
body still comes from the [remote transport cache](#remote-transport-cache),
under the same host policy, freshness rules, and
[Cache-Control precedence](#cache-control-precedence); the memo only keeps
the body's text and what was parsed from it. Emptying the memo does not fetch a URL
again within the same command.

### Reference analysis

`reference_graph()`, `validate_references()`, `composed_references()`, and
related methods build their own memory-only `RunLocalCache` via `make_cache()`
in `markdown/reference/graph.rs`. Every graph build reads its documents from
disk, and `load_markdown()` and TOC heading extraction are deduplicated within
that build. When child composition fetches remote URLs, those bodies use the
same remote transport cache as the compose pipeline, including
`cache_namespace`.

```rust
let options = ComposeOptions::new()
    .with_cache_root(workspace_root)
    .with_cache_namespace("feature-branch");
let request = ComposeRequest::prepare(options, &RequestSnapshot::new(workspace_root))?;

let graph = md.reference_graph(ReferenceGraphOptions::with_compose(&request))?;
```

## Schema Slot Resolution Cache

A schema with `{{ … }}` [slots](./schemas/schema-slots.md) is resolved by
evaluating each slot, which can read data files. So that a program running
many commands (DMLS, or a library caller composing document after document)
does not re-evaluate an unchanged template each time, resolved templates are
kept in a process-wide cache (`markdown/schemas/slots/cache.rs`). Like every
semantic result it lives in memory only: nothing is written to disk, and a
new process starts empty.

Within one command, a template is resolved once and pinned for the whole run
(see [Resolving in a command](./schemas/schema-slots.md#resolving-in-a-command)).
Across commands, a cached resolution is reused only when all of these hold:

- the template is the same: its `$schema` value or trigger payload and where
  it was written, the exact text of every schema file it read, and its slots;
- the request context, the repository, and the Darkmatter build (slot
  resolver version and function catalog) are the same;
- every file it read, every existence answer, and every `ctx` and `env`
  value it read are unchanged;
- the requesting command's `permissions.file-read` and current-run
  approvals allow every read the resolution made without asking, each judged
  for the schema file whose slot made it, so a result that needed an
  approval for one run only is not served to a command without it.

Files are re-checked by `stat` first: a file whose size and modification
time are unchanged counts as unchanged without being reread, and only a file
whose `stat` changed is rehashed. A file open in an editor buffer is always
rehashed, because unsaved edits leave its `stat` alone. A rewrite within the
clock's resolution that keeps the file's size is therefore not noticed. That
is the cost of not rehashing every input on every lookup.

Some resolutions are never reused by another command, because their inputs
cannot be re-checked cheaply: one that called a volatile function (git
history, a network probe) or fetched a URL. One that used a listing
(`find_files`, `find_first_index`, `find_last_index`) is served only within
its own command, because a listing returns only the files that command's
approvals let the slot read.

Failures are cached with their dependencies, like results, so creating a
missing file or repairing a malformed one is a miss and resolves again. A
failure that depends on approvals (a read needing approval, a read denied
for this run) or on invalid permissions, a `schema/cycle` failure,
and a canceled
resolution are never cached.

## Remote Transport Cache

The remote transport cache (`markdown/compose/cache/remote_cache.rs`, reached
through `RemoteFetchRuntime` in `remote_fetch.rs`) stores raw HTTP(S) response
bodies. It is the only persistent cache a compose run uses.

### Enabling it

Persistence is explicit opt-in:

- CLI: `md compose FILE --allow host=HOST --cache-root DIR`
- Library: `ComposeOptions::with_cache_root(dir)`, optionally
  `with_cache_namespace(name)` for branch or profile isolation

Without a cache root, every remote read goes to the network and nothing is
stored. There is no platform-cache fallback.

The store root resolves to `<cache-root>/.darkmatter/cache/v1/`, or
`<cache-root>/.darkmatter/cache/v1/<namespace>/` with a namespace. Pass the
directory that should *contain* `.darkmatter/`, not the `v1` directory itself.

**Configuring a cache root mutates nothing.** The store records the path and
creates directories only inside the write that needs them. A run that writes no
transport artifact, including every local-only compose, leaves a missing root
missing and an existing root byte-for-byte unchanged.

### On-disk layout

```text
<cache-root>/.darkmatter/cache/v1[/<namespace>]/
  manifests/remote/{ab}/{cd}/{hex}.json
  blobs/remote/{ab}/{cd}/{hex}.remote
```

Paths fan out by the first four hex digits of the key or blob hash. The
manifest key is `xx_hash` of the full request URL; the blob is keyed by
`xx_hash` of the body. The blob is written before the manifest, and each write
is atomic (temp file plus rename in the target directory). Concurrent processes
rely on that rename, not on lock files.

### Host policy comes first

A cache root never authorizes a host. `RemoteFetchRuntime::register_and_fetch`
checks the exact-host `FetchPolicy` before any fetch task is created, and
therefore before the transport cache is read. A denied host fails without a
cache read or a network request, even when a fresh entry for that URL is on
disk. The default policy is deny-all; the CLI grants hosts with `--allow host=HOST`,
and `network: allow` in the configuration grants every host (see
[Remote URL References](./remote-url-references.md#allowed-hosts)). Under either,
a body is served from the cache only when its host is allowed now.

### Freshness

Freshness applies only to an entry that is eligible for storage and reuse (see
[Cache-Control precedence](#cache-control-precedence)). A stored entry's
lifetime is:

1. no lifetime for a `no-cache` response (always revalidate);
2. otherwise `--remote-ttl` / `RemoteReadConfig` TTL, when set;
3. otherwise the response's `max-age`;
4. otherwise no lifetime (stale immediately).

`RemoteFreshnessMode` (`--remote-freshness`) then decides what to do with a
found entry:

- `Fallback` (default): serve within the lifetime; past it, revalidate with a
  conditional GET, and serve the stale body if the revalidation request fails
  in transport (the server cannot be reached or answers with an HTTP error
  status). Any other revalidation failure is returned, not covered: a refusal
  by host policy (for example, a redirect to a host the run does not allow),
  an unsupported redirect scheme, a client that cannot be built, or a new
  `200` whose body is not UTF-8.
- `Strict`: serve within the lifetime; past it, revalidate, and fail if
  revalidation fails.
- `Optimistic`: serve the cached body without revalidation, even when stale.

`--remote-refresh` revalidates every found entry, even a fresh one.
Revalidation sends `If-None-Match` and `If-Modified-Since` when the server
previously returned `ETag` or `Last-Modified`. A `304` keeps the cached body
and refreshes the manifest from the `304`'s headers.

Serving stale data is never an implicit consequence of configuring a cache
root: it happens only under `Fallback`, only after a revalidation that failed
in transport, and never for `no-cache`.

### Editor reads

DMLS, the editor's language server, reads this cache when it
[observes a property](./schemas/schema-slots.md#observed-properties) that
loads a URL, so an editor can judge remote data without ever going to the
network. It only reads: it never fetches, revalidates, writes, or removes
an entry, so the cache holds only what an earlier `md compose` stored.

- **Where.** The store a composition with `--cache-root <root>` uses, at
  `<root>/.darkmatter/cache/v1/` with no namespace, where `<root>` is the
  root of the document's file tree: its repository root inside a Git
  repository. A missing store is a cache miss and is not created. The
  `DMLS_CACHE_DIR` setting is for DMLS's own index and plays no part here.
- **Host policy first.** As for a composition, the URL must be allowed
  before the store is opened: by `permissions.network: allow`, or by an
  approval of that URL in the editor's session. A refused URL never reveals
  whether it is cached.
- **Fresh entries only.** An entry is used only within the lifetime it was
  stored with (see [Freshness](#freshness)), judged at the moment the
  editor's job starts. An expired entry, a `no-cache` or `no-store` entry, a
  miss, or an entry larger than what is left of the editor's work allowance
  gives no value: the property stays pending, with no diagnostic. No
  freshness mode applies; the editor behaves as `Strict` without the
  revalidation.
- **Expiry.** The editor remembers the earliest expiry of the responses an
  observation used and withdraws the observation at that moment. The next
  observation finds the entry expired and is pending until a composition
  refreshes the entry.

```bash
# Fill the cache the editor reads, from the repository root:
md compose notes.md --allow host=example.com --cache-root .
# With `permissions.network: allow`, DMLS now judges
# `{{ load_data('https://example.com/people.yaml') }}` from the cached body
# until the response's `max-age` runs out.
```

```bash
# First run: 127.0.0.1 answers 200 with `max-age=0`; the body is cached.
md compose doc.md --allow host=127.0.0.1 --cache-root .
# Second run, same cache: the server now answers 500. The stale body is used.
# If it instead redirects to `localhost`, a host this run does not allow, the
# read fails ("blocked by fetch policy") and the cached body is not used.
md compose doc.md --allow host=127.0.0.1 --cache-root .
```

### Cache-Control precedence

Response `Cache-Control` outranks every freshness mode and the TTL override
(RFC 9111 §5.2.2.4 and §5.2.2.5). Directive names are matched
case-insensitively, the whole directive list is parsed rather than the first
match, and `no-cache="field"` is treated as `no-cache`.

- **`no-store`** is never written and never reused. A new `no-store` response
  is served for the current read only. An existing entry that records
  `no-store` (including a revalidation whose `304` now says `no-store`) is
  ignored, and its manifest and body are removed best-effort. Blobs are
  content-addressed, so another entry could share the removed body; that entry
  simply re-fetches.
- **`no-cache`** may be stored but is revalidated before every reuse, including
  under `Optimistic`. If that revalidation fails, the read fails; `Fallback`
  never serves a `no-cache` body stale.
- **A TTL override** controls freshness only where HTTP permits storage. It
  never makes a `no-store` response storable or a `no-cache` response fresh. A
  zero TTL is *not* equivalent to `no-store`: a zero-TTL entry is still
  written and revalidated on reuse.

### Manifest privacy and versioning

A `RemoteUrlManifest` records the status, `ETag`, `Last-Modified`,
`Cache-Control`, fetch time, expiry, content hash, blob hash, and size. It never
records the raw request URL:

- `redacted_url` is `scheme://host[:port]/path`. Userinfo and the fragment are
  removed, and any query is replaced by the literal marker `?<redacted>`.
- `source_id_hash` is `xx_hash` of the full, unredacted URL, so URLs that
  differ only in userinfo or query never share an entry.

Warnings name only the redacted form. A path segment can still carry a token,
which redaction does not hide. Cached bodies remain potentially sensitive,
which is why persistence stays explicit opt-in.

Two versions are tracked separately:

- `CACHE_VERSION` (currently `2`) is the manifest schema version. Version `1`
  stored the cleartext URL. An entry from any other version is a miss and is
  left on disk, except that one recording `no-store` is still purged.
- `STORE_LAYOUT_VERSION` (currently `1`) is the `v{N}` directory. It changes
  only when the path scheme changes, so old manifests stay findable.

Darkmatter never deletes a cache tree automatically beyond the `no-store`
removal above.

### Failures are warnings

A failed transport-cache write or `no-store` removal never fails the compose or
changes a fetch's outcome. It is recorded in `RemoteFetchStats::cache_warnings`
and surfaced as a compose warning with stage `remote_cache` and code
`system/file/not-readable`, `system/file/not-writable`. An unusable cache root (unwritable, or a regular
file) first fails at the write that needs it, and the fetch stays network-only.

## Cache Statistics

Run-local and transport activity are reported separately:

- `ComposeReport.cache_stats` (`CacheStats`, run-local): `hits`, `misses`,
  `writes`, `inflight_waits`, `errors`. These merge upward through child
  compose reports and render as the `cache:` summary segment.
- `ComposeReport.remote_fetch_stats` (`RemoteFetchStats`, transport):
  `fetched`, `waits`, `policy_denials`, `failures`, `cache_hits`,
  `revalidations`, `not_modified`, `stale_served`, and `cache_warnings`. These
  render as the `remote:` summary segment.

No statistic counts directory creation as a write.

## ContentPolicy: Prerequisite for Persisting Semantic Results

Persisting an expensive or agentic semantic result (for example, a website
summary) requires a `ContentPolicy` that defines when the content becomes
stale. It does not exist yet. A future implementation must meet this contract:

- `ContentPolicy` governs content freshness only. It does not grant network
  access, define artifact identity, choose file placement, or permit persisting
  sensitive data, and it does not enable a cache root by itself.
- It needs a versioned, serializable identity; explicit expiry predicates with
  "any predicate expires" semantics; an evaluator for each predicate; an
  explicit stale action (recompute, serve with a warning, or fail); stored
  generation evidence; deterministic evaluation under an injected clock; and
  fail-closed handling of absent, unknown, malformed, or newer policies.
- Calendar months and years must either define exact calendar arithmetic and
  timezone or be replaced by unambiguous durations.
- A persistent producer must opt in at its own boundary and key its artifact
  on producer kind and version, inputs, dependency closure, and policy
  identity. Shell execution, ICMP probes, and current-value lookups are not
  persistable merely because their document has a policy.

The shared `ContentPolicy` vocabulary is to live in a new dependency-light
library consumed by Research, Darkmatter, and Claudine (Q3). Darkmatter must not
define its own unqualified `ContentPolicy`.

## Known Gaps

- `redacted_url` keeps the URL path, which can itself carry a token.

## Source Files

- `darkmatter/lib/src/markdown/compose/cache/types.rs`
- `darkmatter/lib/src/markdown/compose/cache/runtime.rs`
- `darkmatter/lib/src/markdown/compose/cache/hashing.rs`
- `darkmatter/lib/src/markdown/compose/cache/operation.rs`
- `darkmatter/lib/src/markdown/compose/cache/remote_cache.rs`
- `darkmatter/lib/src/markdown/compose/cache/manifest.rs`
- `darkmatter/lib/src/markdown/compose/cache/store.rs`
- `darkmatter/lib/src/markdown/compose/remote_fetch.rs`
- `darkmatter/lib/src/markdown/compose/expression/editor_reads.rs`
- `darkmatter/lib/src/markdown/compose/shell_expansion/types.rs`
- `darkmatter/lib/src/markdown/compose/expression/data/runtime.rs`
- `darkmatter/lib/src/markdown/schemas/slots/cache.rs`
- `darkmatter/lib/src/markdown/reference/graph.rs`
- `darkmatter/lib/tests/semantic_results_never_persist.rs`
