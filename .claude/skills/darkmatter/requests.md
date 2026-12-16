# Composition Requests and File-Resolution Contexts

Detail behind the "Composition authority" section of [SKILL.md](SKILL.md).

Every entry point that resolves file references takes a `ComposeRequest`:
`compose_with`, `compose_preflight*`, the `collect_*` functions,
`transclusions_with_options`, `ReferenceGraphOptions::with_compose`,
`execute_directive`, and `execute_resolved_shell_values`. A request is
`ComposeRequest::prepare(options, &RequestSnapshot)` (which builds the context
through `build_resolution_context`) or `ComposeRequest::with_context(options,
built_or_derived_context)`. Preparation fixes the repository observation and
reuses it for the builder (one discovery per request), re-anchors a
`ComposeOptions::new()` context on the request directory, and makes `ctx.env`
the context's environment. Magic roots enter only through
`RequestSnapshot::with_magic_root*` (for `md`, the top-level repeatable
`--magic-root <DIR>`, applied in `main` by `request::with_magic_roots`); `ComposeOptions` has no magic paths and no
public context setter. Only binaries call `RequestSnapshot::from_process()`. DMLS builds one
context per repository (`dmls/src/context.rs`, see
[dmls.md](dmls.md#file-resolution-contexts)).
A request's environment is the environment of the one document it composes
(and everything that document transcludes). A host that runs several documents
in one process gives each its own request from its own captured snapshot
(Claudine: one per sequence step, group leg, and `proxy` target). Shell
children inherit the composing process unless the request sets
`ComposeOptions::with_shell_child_environment(ShellChildEnvironment)`
(`shell_expansion::types`): the supplied raw map replaces the inherited
environment, the executable is looked up on its `PATH` (`which::which_in`), and
`PWD` is the command's directory. It reaches `run_action` through
`execute_directive_outcome` (`::shell`, `::shell-block`, frontmatter `$( … )`),
is part of the options' graph identity, and is left out of the compose-cache
fingerprint, like `shell_working_directory`. See
`darkmatter/docs/topics/compose-requests.md` ("One environment per document").
A file source (root or child) outside the request's tree is admitted
trusted-external when only that derivation validates (`source_derivation_for`,
applied to the root in `ComposeRequest::assemble` through
`ComposeOptions::admit_source_in`, which first joins a relative root path to
the request directory). A root learned later goes through the same
admission: `ComposeRequest::with_source_file`/`with_root_source` (graph,
validators, `transclusions_with_options`) admit it, keeping the request's
own admitted derivation for an equal absolute path; `rooted_at(document)`
gives a source-less request the `Markdown`'s source (pipeline root entry,
`extended_for` so pre-flight sees it, `effective_schema_for`); and
`root_document` makes a relative `Markdown` source absolute, because schema
preparation reads the document's own path. Every public root entry point
(the three compose APIs, `collect_effects` behind `compose_preflight` and both
command collectors, the approval and slot-approval entries,
`effective_schema_for`, both graph builders, fresh and prebuilt validation,
`transclusions_with_options`) first calls `admitted_document(document)`: that
plus, for a source-less `Markdown` (not one with `with_context_identity`),
the request's admitted file path, attached without re-reading the buffer.
A generated body beneath a file's frontmatter (Claudine's inline prompt)
names that file and its text with `with_frontmatter_authored_in`, read only
by `InclusionSite::of_frontmatter_value` and the graph's `prologue`/`epilogue`
`value_location`, so a section failure keeps its key and authored position.
Never decide file identity from the raw `Markdown` source at a root; never
call `admitted_document` for `as_markdown` content or inside the pipeline
(nested content composes against the root source without being that file).
A request directory reuses the
options' repository observation (`request_repository_for`) only when it is
that directory's nearest checkout, never by containment. A source whose nearest Git checkout
(`compose::nearest_repository_root`, `biscuit_file::find_git_root`: the
closest `.git` directory or file, so a submodule or a checkout nested inside
the request's tree counts) is not the repository the request's context names
(`compose::names_another_repository`, canonical comparison) is admitted
`SourceDerivation::OwnRepository(Arc<context>)`; containment under a root is
never the test: a
context built at its directory from that repository's observation, derived
by the public `derive_in_own_repository` (trusted external from the built
context, the request's launch `@` scope copied on), and returned by
`source_file_context` whatever request context a consumer passes, so
composition, pre-flight, the reference graph, TOC and fragment targets, and
`prepare_schemas` read one answer. Discovery happens only there, through the
request's `SourceRepositories` memo (`Arc` on `ComposeRequest`, kept by
`derive`/`map_options`/clones): the nearest root once per source directory
(seeded with the request directory's), and one `RepositoryObservation` per
exact checkout root, never looked up by "contains", so visit order cannot
change a source's repository; a lookup, discovery, or build failure keeps the
ordinary derivation. The configuration
snapshot (permissions) stays the request's. `MdRequest::document_context`
applies the same nearest-root rule and calls the same
`derive_in_own_repository` for a directly opened document; it
differs only in choosing the *request* context for a root, where there is no
enclosing request to derive from. The schema stage validates
in the source's derived context (`source_file_resolution_context`), and
`resolve_ctx::document_file_context` recognizes that context by canonical
directory, not spelling (`/var` vs `/private/var`); re-deriving it with
`for_cwd` would drop a `~` tree root.
Unit tests use `crate::markdown::compose::test_request(options)` /
`test_request_in(options, context)`; `lib/tests/l1` uses
`crate::request_support::{request, request_at, request_in, configured,
user_config, context_at, cwd_context}`. Unlike `prepare`,
`ComposeRequest::with_context` does not re-anchor `ComposeOptions::new()`'s
empty anchor, so it discovers the request's repository at the process
directory (the whole monorepo under nextest, ~70 ms per request on Linux and
seconds on Windows); both `request_in` helpers anchor such options on the
context's request directory first. A test calling `with_context` directly
anchors its options itself (`ComposeOptions::for_document`, or a context
captured at its fixture).

**Configuration snapshot.** A request always holds one
`Arc<config::load::ConfigSnapshot>` (`ComposeRequest::config_snapshot()`;
`options.config_snapshot()` mirrors it). Precedence when building:
`ComposeOptions::with_config_snapshot`, then the host capture on the options'
`ctx` (`ComposeContext::with_config_source`, trait
`config::load::ConfigSnapshotSource`; Claudine's invocation attaches one in
`capture_launch_context_in`, holding a `Weak` to the invocation), then
`prepare` loads passively from the observation's committed tree, and
`with_context` loads the user file only when the context names no repository,
else returns `ContextBuildError::ConfigSnapshotRequired`. A config load failure
is `ContextBuildError::Config`. `derive`/`map_options` keep the request's
`Arc` (even when `change` replaces the options); the configuration is outside
the compose-cache fingerprint until permission enforcement reads it.
`RepositoryObservation::committed` holds the tree `ContextCapture::new` pinned
from its `git_handle` (only with the `Repo` group, non-bare root), carried by
`CapturedObservations::with_repository` and `ContextCaptureEvidence::
with_committed_tree`; `capture_resolution_context` returns it beside the
context for hosts (`MdRequest` caches it per repository root and projects the
startup `load_user` snapshot with `with_repository_projection`). The lifecycle
passes it through `StackInputs::config_snapshot` / `ShellValueRequest::
config_snapshot`. A local-only expression context needs none:
`ComposeRequest::local_expression_context` /
`lifecycle::executor::local_expression_context`. Test helpers whose context
names a synthetic (Git-less) repository supply a user-only snapshot
(`ConfigSnapshot::load_user`). CLI fixtures (`md` and Claudine) write
`~/.darkmatter.yaml` (`{}`) by default; `without_user_config()` /
`without_darkmatter_config()` remove it for missing-file tests.

**The context is required, never `Option`.** `ComposeOptions` is only the
settings builder and holds no context. The pipeline runs on `ComposeRequest`,
which `Deref`s to `ComposeOptions`: stages take `&ComposeRequest`, context
views live on the request (`transclusion_options`,
`source_file_resolution_context`, `*_resolution_context`,
`with_accepted_source_file`, `extended_for`), and in-pipeline builder chains
use `request.derive(|o| …)`. `request.resolution_context()` is the
file-resolution context; `request.context()` (through `Deref`) is the
captured `ctx.*` `ComposeContext`, so never name a new request method
`context`. Internal inline passes use `Markdown::compose_with_options(request)`.
`DarkmatterSchemas::new(ctx)`, `CleanSchemaConfig::new(ctx)`,
`ResolutionContext::new(ctx)`, `ReferenceGraphOptions::with_compose(&request)`,
`FileTree::new(path, &request)`, `evaluate_condition_against(expr, data, &ctx)`,
`detect_schema(.., &ctx)`, `resolve_schema*(.., &ctx)`, and
`triggers::scan(&ctx)` all take one; none has a context-free form.
Validators are either context-bound (`ValidatorCache::validator_for(schema,
base, &ctx)`) or structural (`structural_validator_for`, `build_structural_validator`) for
callers with no request (coercion probes, examples, lint): an absolute path is
judged as resolved (it must exist; `match()` judges its full path through
`GlobReference::matches_without_context`, bare and absolute patterns only), and
every value that needs a context is judged by syntax only. Root-union coercion
relies on the absolute-path half to pick an arm by glob, so a `./`/`&`/`^`/`@`
pattern cannot steer coercion.

`match()` patterns are `GlobReference`s (`FileMatchGlobs` wraps one with the
file-name view); the grammar rejects a non-glob-reference pattern at definition
time (`file_match::definition_error`). A context-bound validator judges each
value from its own `cwd`: the document's folder for frontmatter, the caller's
origin for a caller-supplied value (`validate::CallerOrigins`: a top-level
property from the schema stage's `caller_input_records`, found through the
keyword's schema location; a value below a top-level property by its
occurrence, `with_supplied_occurrences(pointer, origin)`, which takes effect only
inside `CallerOrigins::judging(instance, …)`: the scope binds the node at each
pointer of that one instance, since a keyword sees no instance path, so an
authored value of the same text stays the document's. Every validation of a
projected instance runs in that scope: `EffectiveSchema::validate_instance`
and `accepts_as_is`, `rewrite_for_effective` (and its root-arm copy), and
`schema_validation.rs::root_schema_arm_applies`, whose
`judging_supplied_alone` marks an arm refused only for an authored value
outside its glob (`RootArmApplicability::Authored`), which still types the
caller's values when no arm accepts). Never key an origin by a value's text.
Never judge `match()` from the process directory or
from "any containing root". `find_files()` and `::file-links <glob>` call
`list_files` in the document's context and report skipped out-of-tree file
symlinks as `dm.glob.skipped_symlink` (`compose/glob_listing.rs`).

## Data runtime and read set

`compose::DataRuntime` (in `compose/expression/data/`) is the command-scoped memo and
read-set sink, shared the same way as the remote-fetch runtime: an
`Option<DataRuntime>` on `ComposeOptions` (`with_shared_data_runtime()`,
`with_data_runtime(rt)`), cloned into every `ResolutionContext` by both
`expression_resolution_context_in` builders; a root pipeline with none attached
makes its own, so separate library compositions never share. A standalone
`ResolutionContext::new` is isolated. `md compose`, `md graph`, and
`md validate refs` attach one before their first `prepare_request`, so the
reference check, pre-flight, lifecycle, and composition share it. Hosts read
the attached one with `ComposeOptions::data_runtime_handle()`; the
crate-internal `data_runtime()` returns it or a fresh unshared one, like
`remote_fetch_runtime()`. `DataRuntime` exposes `new`, `read_set`, `stats`,
`same_instance`, the observation log (`read_mark`, `observations_since`),
`memo_generation`, and `record_entry` (cache replay into the read set).

A dry run's `PassiveSession` carries `PassiveObservations` (`passive.rs`):
one `DataRuntime`, one `simplified_schema::resolve::buffers::SharedReads`
(`local_reads()`: every local source's bytes, keyed by `SourceBuffers::key`,
first read wins, failures not kept), and one `RemoteFetchRuntime` per authorization
(`RemoteFetchRuntime::authorizes_like`: policy, `network`, concurrency,
freshness, cache-only, store). `with_passive_session` attaches its data
runtime when none is attached, `build_remote_fetch_runtime` returns the held
runtime for its policy, an already attached runtime is kept as
`RemoteFetchRuntime::without_store` (its slot map shared, nothing persisted),
and `SlotSession::for_request` (or `with_passive_observations`) fetches slot
URLs through the held runtime for the grants' policy. A host checking one
invocation in several passes gives each `session.sharing_observations()`
(fresh deferrals, same observations); Claudine's `document_check::Check::session`
and `SequenceCheckRequest::session` do. The session's `deferrals()` list
holds each deferral once (the report), so whether one evaluation deferred is
read from a `PassiveSession::recording_scope()` (`DeferralScope`: every
deferral recorded while open, repeats included, from any handle sharing the
session, scopes nesting) opened around it, never from the list's growth
(`frontmatter_interpolation.rs` per key; Claudine's `record_prompt_reference`,
provider prediction, and `prepare.rs::preparation_record`). There is no
`mark`/`deferrals_since`. Authorization is per read: the
runtime's own policy check and the slot gate run before any memo is consulted.
`PassiveSession::forking_declarations` keeps those shared reads with a
separate set of lifecycle write declarations. A host can declare rewritten
frontmatter by resolved file or by a `WritePattern`. The section parser
applies the same deferral to composition, preflight, and reference analysis,
including a section missing from the cached frontmatter.
Local readers in a dry run read through `local_reads()`: `RunLocalCache`
(`with_shared_reads`, set from the session by the root pipeline and
`graph.rs::make_cache`) for document and heading loads, `passive::read_local_source`
for `::code`, `Markdown::load_observed` in pre-flight collect, and the
thread scope (`buffers::enter_shared_reads`, entered by
`run_compose_pipeline_node`, `build_graph_inner`, and `validate`) for schema
files (`buffers::read` consults it after guards) and `Markdown::try_from`,
which reads through the scope in force. `verify_descendants` opens afresh.
The one open is `buffers::open_source` (counted per path by
`simplified_schema::work_counters::source_opens`; `md`'s `test-fixtures`
seam `MD_TEST_SOURCE_OPENS`, `cli/src/source_open_log.rs`, logs each).
Tests: `lib/tests/l1/passive_shared_observations.rs`,
`cli/tests/l1/compose_shared_observations.rs`.

A `SlotSession` owns one `DataRuntime` too (`SlotSession::new(data)`, or the
request's via `options.data_runtime()`), and `observe_properties` (DMLS
property observation) runs every property of one pass over that runtime and
one `IterationBudget` (`session.rs::observation_parts`). So the editor reuses
one read, parse, and bind across properties loading the same file, through
the same memo layers composition uses; only `ResolutionContext::editor`
changes how a source is resolved and read (expressions.md, "One loader for
every surface").

- **Observation log** (`runtime.rs::Observation`, `ObservationKind::{File,
  Url, Exists, MissingProbe, Listing, Glob}`): every input-reading function
  observes what it read, hashed at read with BLAKE3 (`RawSource::hash`
  keeps it on the raw memo entry, so a memo hit observes again; a contract's
  observations are kept per memo key). `observe` also adds the entry to the
  read set, except a `Glob` (a `find_files` pattern is not a path). A failed
  read observes `hash: None`. `capture_observations(f)` is a thread-local
  frame: the slot gate's post-call check and the slot evaluator use it so a
  concurrent document read on another thread never mixes in.
- **Slot read gate** (`expression/read_gate.rs`): `ResolutionContext::slot_gate`
  is set only by the schema-slot evaluator. `authorize_slot_read` runs at the
  content/fetch sites (`load_data` before `record` and the memo,
  `load_markdown`, URL `file_exists`) and the listing sites (`find_files` per
  pattern root, `find_*_index` per existing parent folder) before any I/O;
  `ResolutionContext::gate_schema_reads` wraps a schema resolution
  (`DataRuntime::prepare_contract`, `validate_schema`'s `validate`) in
  `simplified_schema::resolve::buffers::guarded`, so each schema file is
  judged before `buffers::read` opens it (a refused contract is not
  memoized). `functions::call_entry` then checks every
  observation a `reads`-registered function made before returning
  (`authorize_slot_observations`, a `Glob` judged by its pattern's roots; an
  unnameable input is refused). Frontmatter interpolation always excludes
  `$schema` (`with_schema_excluded`): only the slot resolver evaluates slots.
  `ExpressionError::SlotReadRefused` is never recovered (`try_frontmatter`
  re-raises it, with every `withholds_result()` failure). With no gate nothing changes.

- **Memo shape** (`runtime.rs`): contracts are prepared once per document
  context and written text. Three layers share one generation: a raw source
  (`RawSource`: decoded text or the first invalid UTF-8 offset, size, BLAKE3
  hash) keyed by identity alone (canonical path or normalized URL); a parsed
  source keyed by `SourceKey { identity, format, delimiter }` (effective
  values, so defaults and aliases share); a bound result keyed by that plus
  the contract key (the unsorted `to_json_schema_with_definitions`
  serialization, the bare declaration, and the sorted import identities;
  empty for an omitted or `null` `as`, so `load_data(f)` and
  `load_data(f, null)` share one bind) and the effective `HeaderMode`
  (a name list keys by its names, so two lists bind twice over one parse). So two delimiters read once and parse twice, and two
  contracts parse once and bind twice. `reads` counts raw loads only;
  `source_hits` counts parse-layer hits. Each layer is single-flighted
  against the generation of the entry below it (`single_flight` passes a
  stale generation on), so an in-flight read never fills the new maps after
  `invalidate_memo`. Entries are
  `Arc<OnceLock<Result<…, Arc<DataError>>>>`, filled without holding the map
  lock; a memoized error gets the current call site only at projection. The
  memo holds in every `CacheAccessMode`. `RemoteNotEnabled` (the reference
  check has no remote permission) is never stored.
- Failure identity survives the memo because the memo stores the typed
  `Arc<DataError>`. A source miss is `DataError::FileReference` (flattened to
  `ExpressionError::FileReference`); a contract import that cannot be read is
  `DataError::ContractImport` (kept inside `ExpressionError::Data`, worded and
  projected like a file reference, never a deferral); a data failure
  re-raised by `as_markdown` is `ExpressionError::NestedData`. Read them only
  through `ExpressionError::data_failure()` and `file_reference_diagnostic()`;
  never rebuild an import as `ExpressionError::FileReference`, which would
  make it recoverable (`provenance_tests.rs` beside `data/runtime.rs`).
  A contract import is not the data source, so `ContractImport` is never
  recovered by `try`; `nested.rs` marks a data failure from an `as_markdown`
  child as `NestedData` so an enclosing `try` never takes it for its own read
  (always fatal).
- `try` never writes its fallback into a memo layer or the read set: the memo
  keeps the source's result or failure under its usual keys (a later
  unguarded call fails from it; another `try` can pick a different fallback),
  an executed fallback's own reads are recorded, and an unexecuted one adds
  none, so a guarded read set equals the unguarded one. A deferral
  (`DataError::is_deferral`) is never memoized
  ([Recovering from read failures](../../../darkmatter/docs/topics/darkmatter-expressions.md#recovering-from-read-failures)).

- Reads are recorded at the operation boundary, never in `resolve_arg`:
  `functions/fs.rs::load_markdown` (the five Markdown readers), `file_exists_fn`,
  `load_data` (probed candidates on a miss, `record_probed_candidates`), the
  path functions (`observe_reference_probes`: candidates up to the first that
  exists), `has_skill` (each probed folder), `find_*_index` (the listed
  folder), and the schema files a contract (`DataRuntime::prepare_contract`,
  inside the memo's prepare closure) or `validate_schema_fn` read. Those two
  wrap the preparation in `simplified_schema::resolve::observed::collect` (and
  `buffers::recording` for the texts to hash) and record `Observed::read` on
  success and failure alike, plus every `Observed::searched` location not read
  (a missing import is a dependency); never reconstruct reads from a returned
  value or an error. Embedded schemas read nothing. Record after resolution,
  before reading, so a failed read stays in the set. `load_data` and
  `load_markdown` read bytes through `simplified_schema::resolve::buffers::read`
  (an editor buffer inside a `buffers::with` scope, else the file).
- `invalidate_memo()` runs after every executed command attempt
  (`shell_expansion::execute_prepared_outcome`'s run closure,
  `MdShellRunner::execute`), never for a cached or skipped one, and after
  every side effect the shared executor handed to the effect engine, failed or
  not (`StackExecutor::dispatch_side_effect` calls
  `LifecycleHost::side_effect_attempted`; `MdStackHost` invalidates, Claudine's
  host keeps the no-op default because its lifecycle expressions get a fresh
  runtime each). There is no end-of-event clear: a guarded-off or all-`info`
  stack keeps the memo. It swaps in empty source, bind, and contract maps (a regenerated
  imported schema must not be served stale); a generation counter keeps a
  load already in flight from filling the new maps. It never clears the read
  set.
- A body read-side call after a command is left pending by body
  interpolation and evaluated by the shell stages after the commands before it
  ran (compose.md "Reads after a command"), so it sees their invalidation; a
  structural read (page-block condition, collection source or callback) is
  decided before any body command. Tests: `lib/tests/l1/load_data_runtime.rs`.
- `read_set` is on `ComposeReport` (unioned by `merge`) and `ComposeFailure`;
  `ComposeRequest::read_set()` snapshots it.
