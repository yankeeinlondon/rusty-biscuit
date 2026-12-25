---
hash: ef46db3751d8e999-8c8798e28a36f7d9
last_updated: 2026-09-20
---
# Compose Pipeline

## Contents

- Pipeline Overview
- API
- Demand-Driven Runtime Context Evidence
- Text Replacement
- Interpolation
- ComposeReport
- Pre-Flight Shell Approval
- Shell Command Caching
- Error Handling
- Transclusion
- Module Structure

Use heading search to jump to the listed subsystem.


The darkmatter compose pipeline provides document preparation through four phases:
Inline Pre, Transclusion, Inline Post, and Finalization.

Host binding presentation uses the lookup's configured name-coercion keys
for globals as well as document values; typed evaluation stays unchanged.
`HostGlobals::with_document_fallbacks` is an explicit opt-in for migration
diagnostics: a present property (including null) in the reading document
wins for those selected roots, while an absent property reads the registered
fallback. Normal lexical roots keep whole-root shadowing. Body and
frontmatter seed lookups share this rule, including transcluded children;
the selected fallback roots participate in the compose fingerprint.

## Pipeline Overview

**Inline Pre** (serial):

Before the numbered stages, a schema-aware input prelude applies the effective
schema to immutable caller records containing each property's raw value and
captured file-resolution origin. An exactly selected eager or non-recursive
lazy `file` arm binds a `FileValue` (the selected file's identity) and writes
its launch-checkout spelling into the frontmatter; eager requires an existing
file, while lazy binds the first ordered candidate without probing it. The raw
record remains available for fresh preparation. Ordinary strings and
document-authored file references keep their existing source-relative and
repository-aware rules. See [File values](#file-values-spelling-and-identity).

Command-line setters (`md compose doc.md author.name=Alice`) apply here too, per
document, in `compose/setters.rs`. `classify_token` is the one setter grammar;
`SetterPlan::new` settles overlaps before any document is read. `apply_setter_plan`
runs right after `prepare_schemas` and before caller-file projection, at the
pipeline and at both pre-flight walks: a copy with every value guessed selects the
schema, then each value is read once through its declared type. A setter is not in
`set_overrides`, so any new reader of caller overrides must also consult
`options.setters`. Caller records cover only what a setter supplied:
`setter_bindings.whole_keys` joins `caller_input_records`, and a nested setter is a
`NestedSetterRecord`, so an authored sibling keeps its own origin. The schema stage
walks both into `SuppliedLeaf`s (`schema_validation::CallerInput`, every string below
a top-level property), which arm selection, classification, and projection share;
`SuppliedLeaf::selection` follows a union above the leaf only into the arms that
accept the value the instance holds there, judged from the leaf's origin (every
arm when none does), so a discriminator that rules out a file arm leaves the
leaf a string;
`PreparedSchemas::adopt_supplied_values` carries their origins to later validation,
and `reported_from_caller_origin` rewrites a no-match verdict on a value no union arm
projected, which the validator looked for in the document's folder.
Failures are
`MarkdownError::Setter` (`command/malformed`, `parameters/ambiguous`,
`parameters/invalid-type`, `parameters/invalid-value`). A supplied value
that fails schema validation reports the parameter classification, with
`origin: caller`, `detail.via: setter`, and its pointer in `detail.property`.
The receiving document supplies the file when known. The displaced value
supplies no coordinates.

1. **Frontmatter Interpolation (pass 1)** - `{{ variable }}` in frontmatter resolves before effective state is built; materialized caller-file parameters already expose their spelling and bound identity, and keys referencing an authored whole-value `$(...)` are deferred to pass 2; each string is scanned once (see [Inserted Text Is Data](#inserted-text-is-data))
2. **Schema Validation** - Validate frontmatter against `$schema` or `ComposeOptions::baseline_schema`. Runs after `--set` / `--state` overrides and frontmatter interpolation, but before shell expansion. **Converts** values to their declared types at every declared depth through the shared coercion engine (default-on, e.g. the string `"true"` → real boolean; each top-level property commits on its own) and writes the converted values back into frontmatter, skipping pending values. Before converting it inserts the default of every missing or `null` property, required or optional, that `DocumentFiles` has not already filled before pass 1 or as its container resolved (never into the source file; inserted paths become data; a declared but unwritten property without a default gains no key; see schema.md "Composition and validation"). The passive call check (`call_precheck.rs`) runs before this stage and before frontmatter interpolation. Each pass gets a `schema_validation::PendingDeferral` saying what a later stage will resolve: `BeforeShell` defers an authored whole-value `$(...)` key (even after pass 1 interpolated its arguments), a problem whose own path (or nearest existing ancestor) holds an authored `{{ }}` template the schema did not already accept as `deferred` (`schemas::awaits_rendering`, shared with `validate_with_options(Defer)` and Claudine's launch pre-validation; a literal sibling's problem, and an unknown or missing key on a collection, are always reported; `PendingDeferral::defers_problem`), and the `provisional_keys` a non-deferring pass 1 (shell discovery) resolved from a command's unexpanded text; `$(...)` text anywhere else is never expanded and is judged now. Other data (a data override, an expression result, a decoded literal token) is never pending. Deferral applies only when frontmatter shell expansion is enabled (or `defer_shell_pending_schema_problems`); when it is disabled every problem fails fast. After shell expansion and interpolation pass 2, `run_with_registry` runs again against the same effective schema (document, baseline, matched triggers) and judges the resolved values with `PendingDeferral::Final` (nothing deferred). The only opt-out is `ComposeOptions::with_caller_owned_post_shell_verdict(true)` (set by Claudine's `canonical_compose_options`, whose `prepare_*_with_schema` re-validates and drops invalid optionals): then, unless `trigger_schemas` is on, compose runs only `verify_projection_stability` and `validate_typed_shell_values`. **Trap:** never gate this pass on `trigger_schemas` alone — `--disable schema-triggers` removes trigger schemas, not the document/baseline verdict on resolved values
3. **Frontmatter Shell Expansion** - top-level frontmatter values whose *authored source* is a whole-value `$(cmd)` execute after interpolation and write trimmed `stdout` back into frontmatter. Tokens in executed position follow the `$()` token-resolution ladder (literal → `name(...)` safe function → executable → frontmatter property → null); an all-expression `$()` is rejected with a `{{ }}` suggestion
4. **Frontmatter Interpolation (pass 2)** - resolves the keys deferred in pass 1 against the now-concrete shell-expanded values
5. **Text Replacement** - `replace:` frontmatter replaces literal strings
6. **Page Blocks** - `::block`/`::end-block` conditional regions
7. **Interpolation** - `{{ variable }}` expressions expand to values; under an inclusion with an effective `interpolate=false` only active directive inputs evaluate and prose stays literal (see [`interpolate=` on `::file` / `::url`](#interpolate-on-file--url-internals))
8. **Shell Expansion** - Execute `::shell` directives execute approved commands and inject combined `stdout` + `stderr`
9. **Link Resolve** - Resolve all local link targets (Markdown hyperlinks/images and supported HTML embeds) to absolute paths

Schema-selected `file` caller overrides are materialized during this stage.
Lazy local values bind the first unprobed candidate; eager values bind the
first existing regular file. Either way the frontmatter holds the spelling and
`ComposeReport::file_values` the identity. `ComposeOptions` retains the raw
override and accepts per-property file-reference origins so independently
authored layers—CLI setters, proxy inputs, and sequence task parameters—can be
folded without re-anchoring. `materialize_caller_overrides` exposes that same
schema stage for a provenance-preserving handoff; it does not run the rest of
the compose pipeline.

**Transclusion** (prepared serially, resolved concurrently via Rayon):


- `::file ./doc.md` - Include markdown with recursive processing
- `::code ./main.rs` - Include as fenced code block
- `::toc-linking` - Generate heading link lists from external documents' raw source headings
- `::file-links` - Discover document files and render as a linked file tree
- `prologue` / `epilogue` - Frontmatter-driven file includes
- `when="..."` conditions, cycle detection, depth limits
- Heading re-leveling for included markdown (H6 overflow handled gracefully)
- A failing child becomes a `_Could not transclude …_` notice under lenient
  mode, except fatal classes (`transclusion_failure_is_fatal` in
  `pipeline/phases.rs`): cycle, depth, remote fetch, missing runtime context,
  `NotPreApproved`, and any shell span failure (`MarkdownError::shell_span_failure`),
  so a partial's unhandled `::shell`/`::shell-block`/`$( … )` failure fails the
  composition exactly as it would inline

**Inline Post** (serial):

- **Cleanup** - The guarded cleanup engine (`cleanup_content_with`) under
  explicit overrides built from `ComposeOptions`, never the document's
  `style.markdown`: `unwrap` on by default
  (`with_incidental_newline_mode(IncidentalNewlineMode::Preserve)` turns it
  off), `with_fixed_width(...)` (implies unwrap), `with_indentation`
  (default 4), `with_list_spacing` (`ListItemPadding`, default preserve). It
  leaves the body unchanged on refusal and no longer strips trailing
  whitespace or forces a final newline. See [cleanup.md](cleanup.md).
- **Normalization** - Adjusts heading levels

**Finalization** (root-only serial):

- **Link Normalization** - Converts absolute link destinations back into portable
  references through `biscuit_file::PortablePath` (default strategy, root document's
  context): verified bare tree-root (`docs/x`), nearby relative (`./x`, `../peer/x`), `&repo/path`, a declared `{{VAR}}`
  (written as the literal `{{{VAR}}}` so recompose is stable), `~/`, else the absolute
  path is kept with a `link_normalization` warning (the document still holds a
  host-tied link); `ComposeOptions::with_absolute_fallback_warning(false)`
  suppresses it. `#frag` / `?q` / `:line` suffixes are split and reattached. No variable
  is portable by default: declare names with `PORTABLE_ENV_VARIABLES` or
  `ComposeOptions::with_portable_env` (the old `with_env_path_whitelist` and its
  `PROJECT_ROOT` / `DOCS_BASE` defaults are gone). See
  `darkmatter/docs/inline/link-normalization.md`.

## API

```rust
use darkmatter::markdown::{Markdown, compose::{ComposeOptions, ComposeOperation, ComposeRequest, RequestSnapshot}};

// Every compose takes a prepared request. Binaries snapshot their process
// once; libraries and tests use `RequestSnapshot::new(dir)`.
let snapshot = RequestSnapshot::from_process()?;
let (composed, report) = md.compose_with(&ComposeRequest::prepare(ComposeOptions::new(), &snapshot)?)?;

// Only run specific operations
let options = ComposeOptions::new()
    .only(&[ComposeOperation::Interpolation])
    .with_external_state(json!({"key": "value"}))
    .with_fail_fast(true);
let (composed, report) = md.compose_with(&ComposeRequest::prepare(options, &snapshot)?)?;

// Disable specific operations
let options = ComposeOptions::new()
    .disable(ComposeOperation::Cleanup)
    .disable(ComposeOperation::Normalization);

// With a custom baseline schema (CLI: `md compose --baseline-schema <path>`)
let baseline: simplified_schema::SchemaRoot = /* ... */;
let options = ComposeOptions::new()
    .with_baseline_schema(baseline);

// Cleanup options
let options = ComposeOptions::new()
    .with_incidental_newline_mode(
        darkmatter::markdown::cleanup::IncidentalNewlineMode::Preserve,
    )
    .with_fixed_width(80);

// Full pipeline with transclusion (requires source file path)
let md = Markdown::try_from(std::path::Path::new("docs/root.md"))?;
let options = ComposeOptions::new()
    .with_source_file("docs/root.md");
let request = ComposeRequest::prepare(options, &snapshot)?;
let (composed, report) = md.compose_with(&request)?;
println!("{}", report.summary());
```

`Markdown::compose_with_frontmatter_hook(&request, &mut hook)` is
`compose_with` plus one host callback, `ResolvedFrontmatterHook`, called for
the root document only, after its frontmatter fully resolves (both
interpolation passes and every `$( … )`) and before any body stage: it may edit
the request environment the body, transclusions, and `as_markdown()` read. The
hook is a borrowed parameter threaded to `run_compose_pipeline_node`, never a
`ComposeOptions` field, so a non-`'static` host closure fits and no compose
runs twice. Claudine selects a prompt's launch identity with it. User docs:
`darkmatter/docs/topics/compose-requests.md`.

`ComposeRequest::prepare` fails with `ContextBuildError` (relative request
directory, opening reference outside the request's repository, repository
discovery error) instead of letting a bad context surface later as a missing
file. Every file-reference error keeps biscuit-file's `ResolutionFailure`;
read it with `resolution_failure()`, never from message text. User docs:
`darkmatter/docs/topics/compose-requests.md` and
`darkmatter/docs/errors/file-reference-failures.md`.

## Demand-Driven Runtime Context Evidence

Darkmatter exposes the capture requirements separately from population:

```rust
use darkmatter::markdown::compose::{
    ComposeContext, ContextCaptureEvidence, ContextGroup, ContextRequirements,
};

let requirements = ContextRequirements::for_document(&markdown);
if requirements.contains(ContextGroup::Git) {
    // Ask the invocation owner for its retained Git evidence.
}
let evidence = ContextCaptureEvidence::new(invocation_environment)
    .with_git(git_info)
    .with_merge_conflicts(conflicted_paths)
    .with_repository(repository_root, repo_info)
    .with_file_changes(file_changes);
let context = ComposeContext::capture_with_evidence(
    source_base_dir,
    &requirements,
    &evidence,
);
```

`ContextRequirements::for_content` scans active `ctx.*` references in one
content fragment. `for_document` scans every frontmatter string at any depth
(`for_frontmatter`, lifecycle blocks included) and the body, preserving
interpolation-literal masking and date/time aliases. The body follows body
interpolation's executable-span rule: a mention inside a fenced or indented
code block demands nothing unless the document sets
`interpolate_code_blocks: true`. Exception: under an effective
`interpolate=false` inclusion only active directive inputs demand anything
(`for_document_with`, see "`interpolate=` on `::file` / `::url`"). `all`, `contains`, `iter`, and `union` support
explicit orchestration without exposing the population modules. Date/time is
always present in a requirements set.

Calls to `package(`/`package_area(` demand `Repo` and `ipv4(`/`ipv6(` demand
`Network` (`FUNCTION_GROUPS` in `capture/groups.rs`). Those functions read
`CapturedObservations` (package roots with names, scoped interface addresses)
retained on the `ComposeContext` beside the JSON values and copied into
`ResolutionContext::observations`; they never rediscover topology or
interfaces. A call whose group was never captured fails with the fatal
`ExpressionError::FunctionContextNotCaptured`. A call the function's spec
makes a compose error (`recent_commits(0)`, a URL passed to `package`) returns
`ExpressionError::ContractViolation`, which `is_authoring_fatal` never demotes
to a warning; use `Other` only for failures a lenient caller (subtree,
preflight discovery) may tolerate.
`recent_commits(count)` demands
no group: each reached call walks history from the file-resolution
`repository_root` and renders through the capture's `render_recent_commits`.
It is the lazy half of the first variable/function pair (R29): `ctx.recent_commits`
is the eager snapshot in the same rendering. Both use the catalog's one
`recent-commits` shape (the function returns the catalog's helper;
`context-variables.yaml` declares an equal local helper, since a callable
catalog is not importable, and a test pins the two equal), and
each side's description names the other; there is no shared descriptor entry.

`has_agentic_cli(agent)` demands `Agent`; the capture retains a lazily scanned
`InstalledAiClients` `PATH` index that every clone of the request shares, and a
name outside the generated `AGENTIC_CLI_NAMES` table is a `ContractViolation`.
`has_alias`, `has_builtin_function`, `has_user_function`, and the shell half of
`can_execute` demand no group: `ResolutionContext::shell_probe` is a
`ShellProbe` built from the request environment's `SHELL` (Windows falls back
to `pwsh`, then `powershell`, on that environment's `PATH`). One launch answers
all three kinds through `shell_expansion/launcher.rs`, the bounded launcher
alias resolution shares; the name reaches the shell only as an environment
variable and is never executed. `ResolutionContext::default()` disables
probing, and `ComposeOptions::suppress_shell_probes` (set by shell-command
preflight discovery) keeps preflight from launching a profile. `can_execute`
checks `has_binary` first and skips the launch when it succeeds.

`as_markdown(content)` composes `content` through `compose/nested.rs`: the
calling pipeline installs a `NestedComposeSlot::Active` handle on
`ComposeOptions` (and so on the frontmatter and body `ResolutionContext`s) per
document. The child reuses the caller's options with the root source as its
resolution base, the request context epoch, the shell runtime, and the
transclusion ancestry: each call pushes a unique node, so `as_markdown` and
`::file` share `max_transclusion_depth`, and a cycle or depth failure below the
call is restored as the typed `TransclusionError` when the caller finishes.
Other nested failures are `ContractViolation`s naming the call site. Root-only
stages (link normalization, the pre-approved gate) key on
`PipelineRuntime::is_root`, not stack depth. The result is the composed body
plus only the frontmatter keys the content authored; nested warnings carry an
`as_markdown > <stage>` stage. Surfaces outside a compose request
(`local_expression_resolution_context`, passive validation) leave the slot
`Unavailable`, where the call is a `ContractViolation`.

`ping(address, timeout?)` and `ping_under(address, timeout, attempts?)` are
network effects under their own grant, separate from HTTP fetch permission even
though both are spelled `--allow host=HOST`. `ComposeOptions::icmp` is an
`IcmpAuthority` (`compose/icmp.rs`) projected into every `ResolutionContext` the
request builds; its grants are derived from `remote_read_config.allowed_hosts`
on each projection, so the flag stays the single entry point. An exact IP
literal grants ICMP *and* keeps its existing exact-HTTP meaning (a spelled IPv6
zone constrains the grant to that zone); a strict CIDR grants ICMP only and is
withheld from the `FetchPolicy` allowlist by `RemoteReadConfig::http_hosts`; a
hostname or wildcard grants HTTP only and never authorizes an address
indirectly. The address argument is a validated `ScopedIpAddr` literal — no DNS
— and the budget goes through `sniff::network::icmp::ProbeBudget::from_millis`,
which range-checks before converting, so a non-finite, non-positive,
fractional, or overflowing number is a `ContractViolation` before any packet.
An ungranted target answers `null`, records one warning on the authority's
shared sink (drained into `ComposeReport::warnings` at the root), and sends
nothing even for a multi-attempt call; a send failure is a `ContractViolation`
that aborts the series after earlier replies. `ping` maps to `true`/`false`,
`ping_under` adds `"unstable"`. Transport is `sniff::network::icmp`; the
authority owns an injectable `EchoProbe` so tests are deterministic, and its
discovery mode is what makes preflight passive.

`ContextCaptureEvidence` carries the invocation environment plus optional
Sniff-owned `GitInfo`, file changes, `RepoInfo`, `LanguageBreakdown`, Markdown
metadata, `OsInfo`, `HardwareInfo`, and GPU observations. Its builders
distinguish **not supplied** from an explicitly observed absence (`None` or an
empty vector). `with_documents_for_source` derives the canonical best matching
skill from a supplied repository root/topology and source directory without
performing Git or topology discovery.

`ctx.merge_conflicts` comes only from `with_merge_conflicts` (Sniff's
`FilesystemObservation::detect_merge_conflicts`, an index-only read). It is
never derived from `GitInfo.file_changes`, which a summary Git request leaves
empty; deriving it that way once made every embedded compose report no
conflicts. With the Git group requested and a repository supplied through
`with_git`, an unsupplied slot is a `git.merge_conflicts` partial capture.

Supplied capture is fail-closed. If a requested fact was not supplied,
Darkmatter emits the existing `PartialRuntimeCapture` diagnostic and populates
the group's empty/null projection. It never fills the gap by reading ambient
CWD, HOME, environment, Git, repository topology, OS, hardware, or GPU state.
The injected environment is used for both `env.*` and the `ctx.agent` /
`ctx.model` projection, so later process-environment mutation cannot change the
capture.

The supplied entry points are:

- `ComposeContext::capture_with_evidence`
- `ComposeContext::capture_for_content_with_evidence`
- `ComposeContext::capture_for_document_with_evidence`

Existing `ComposeContext::capture_for_content`,
`ComposeContext::capture_for_document`, and `capture_for_dir` remain
ambient compatibility APIs and use the same `populate_*` code. They read no
process environment: their `env` starts empty and a request installs the
snapshot's (`align_context_environment`). Internal group captures take the
environment from their caller (`capture_runtime_context_for_groups(dir,
groups, &env)`: `CtxLookup::new(dir, &env)` from a condition's context,
`AnchoredRefresh` from its request). The
CWD-based `ComposeContext::capture()` is gone, and `capture_minimal()` (what
`ComposeOptions::new()` uses) is anchored at an empty path until a request
re-anchors it, so neither reads the process directory. Ambient capture
snapshots the environment once and reuses its original `GitRepo` handle for
file changes rather than discovering the repository a second time. Shell
directives of a pathless source run in `context.cwd()`
(`resolve_working_directory(opts, source, &context)`), never the process
directory.

### Lazy reserved root (`current`)

`context/current.rs` owns the request's refresh authority. Three pieces:

- `CurrentProvider` — the invocation's capability to observe **one** cataloged
  key now. A `DarkmatterOwned` request (`ComposeOptions::for_document`,
  `ComposeOptions::new()`) installs `AnchoredRefresh`, which re-captures a
  mutable key's group at the context's retained anchor and answers
  `Repo`-group keys from the request's one repository observation (D3) — the
  eager `Repo` capture, or one discovery at the anchor. `for_document` is the
  request boundary: it fixes that observation at creation, before validation,
  pre-flight, or compose run. A request built through `new()` or
  `new_with_context(..).with_context_authority(DarkmatterOwned)` is fixed when
  its `ComposeRequest` is prepared (adopting the context builder's discovery
  when the context is anchored at the request directory), unconditionally — not gated on whether the
  root plans a `current.repo*` read, because a transcluded child may be the
  only reader and a child pipeline never establishes request state. The
  provider never discovers. `ComposeOptions::with_current_provider` installs
  an embedder's own. A caller-supplied or caller-extended request with no
  provider observes nothing.
- `CurrentAuthority` — request-owned, carried on `ComposeOptions` beside
  `IcmpAuthority`, projected into every `ResolutionContext` and into
  `EffectiveStateBuilder::with_current_authority`. It owns the shared
  `PartialRuntimeCapture` sink the root pipeline drains into
  `ComposeReport::warnings`, and has a `discovering()` mode preflight installs
  so a passive walk observes nothing.
- `CurrentScope` — the per-lookup memo, cleared at every expression boundary by
  `EvaluationLookup::begin_expression_scope`. The boundary is called by
  `Evaluator::{eval, eval_value, eval_json}`, `conditions::evaluate_condition`,
  and the two `$()` ternary evaluations. That is the Q2 memo scope: repeated
  reads of one key inside one expression agree; the next expression refreshes.
- `CurrentAuthority::memoized()` — an embedder's wider memo. It wraps the
  authority's provider so every read through the returned handle (and its
  clones) shares one observation per key; calling it again starts a fresh
  memo. Claudine memoizes once per lifecycle event.

Resolution rules, enforced in `EffectiveState` and `FrontmatterSeedState`
**before** frontmatter and external state, so neither can shadow a reserved
root. Subtree compose's `EvaluationSession` resolves reserved roots through
the document lookup first, and refuses to register a global under one
(`BindingError::ReservedName`):

- `current.<key>` where `<key>` is cataloged: an `Invocation` or `Document`
  key is request-owned and reads the eager capture; every other group refreshes
  through the provider.
- A key the provider does not hold is `null` plus one `PartialRuntimeCapture`
  diagnostic — never the stale `ctx` value and never ambient discovery.
- A key no `ContextGroup` owns is admitted only when the authority's catalog
  (`CurrentAuthority::with_catalog`, set by
  `ComposeOptions::with_global_catalog` or, winning, the
  `with_selected_host` profile's globals) lists it as an extension member
  (`CurrentScope::extends`); it always goes to the provider, and
  `AnchoredRefresh` answers it `Unsupported`. Without that catalog it is
  `ReservedRootPathUnknown`. The call checker types it from the same catalog
  (`DeclaredTypes::with_global_catalog`, declared nullability, no guard
  refinement of `current` paths).
- Bare `current` enumerates the descriptor names, then the catalog's
  extension members (`current_enumeration`), with null values. A member or
  bracket step on it (`current['x']`, `(current).x`) selects from that
  listing, so it is `null`: only a dotted `Variable` path reaches
  `CurrentScope`. The checker agrees through `scope/projection.rs::listing_step`
  (`BindingId::CurrentListing`, always typed `null`); keep the two in step if
  `current` ever gains a `resolve_index` answer.
- Any other path (`current.ctx.x`, `current.env.x`, `current.<typo>`) raises
  the authoring-fatal `ExpressionError::ReservedRootPathUnknown`.
- `current_env` is not reserved: it is an ordinary frontmatter property
  (absent → `null` plus `interpolate/undefined-untyped` or `condition/undefined-untyped`). No expression
  reads the live process environment; `env` is the request's one captured map,
  and a request composes one document (see [requests.md](requests.md)).

`DeferredCapabilities` (`capture/capabilities.rs`) is the planning twin of
`ContextRequirements`: it names the `current` keys and cataloged function
calls a source can reach, and observes none of them. A
`current.*` reference adds no eager requirement, and an eager requirement never
answers a `current.*` read. `ComposePreflightReport::deferred_context` carries
the union across the walked graph.

### Checked `ctx.*` lookup

`context/checked.rs` classifies each `ctx.<key>` read into one of four
outcomes: `Present`, `NotCaptured`, `ProjectionMissing`, or `Unknown`.
Classification uses only `ContextGroup::for_key`/`projected_keys` and the
snapshot's `capture_requirements()`. Expression evaluation reads through
`EvaluationLookup::resolve`, which `EffectiveState`, `ResolvingLookup`,
`FrontmatterSeedState`, `ShortcutLookup`, `CtxLookup`, `DeferrableLookup`, and
`EvaluationSession` override. Outside a local scope a bare name is a document
property only (inside one, `ScopedLookup` answers the nearest local first): no
lookup falls back to `ctx` (the parity inventory in
`compose/tests/lookup_parity.rs` lists every implementation and probes it).

- A captured group must project every key it owns, with `null` for absence.
  `ProjectionMissing` raises `ExpressionError::ContextProjectionInvariant`
  (authoring-fatal).
- `NotCaptured` raises `ExpressionError::ContextNotCaptured`, which is
  authoring-fatal.
- Both errors stay typed through every wrapper:
  - `ConditionError::Eval` and `TransclusionError::ConditionEval` carry a
    `cause`.
  - `$()` ternary evaluation uses `ShellExpansionError::ExpressionEvaluation`.
  - Body interpolation errors carry the on-disk document.
  - `MarkdownError::missing_runtime_context()` finds either error in the chain.
  - Lenient transclusion treats either error as structural, so no notice
    replaces the child.
- Pre-flight discovery does not own the verdict:
  - Each document it walks reads `ComposeOptions::extended_for(document)`,
    and its children inherit that context.
  - Its inline body compose sets `defer_missing_runtime_context`.
  - A `$()` value left raw by a missing capture reports that error, not
    `DynamicCommandShape`.
- A `$()` ternary prepares both branches before evaluating its condition, so
  both branches are checked.
- Growth is decided by `ContextAuthority`, set on `ComposeOptions`:
  - `CallerSupplied` is frozen. It is the default for `new_with_context` and
    `with_context`.
  - `DarkmatterOwned` uses `ComposeContext::extend_ambient`, which discovers
    at the retained anchor and never reads CWD. It is the default for
    `ComposeOptions::new()` and `ComposeOptions::for_document`, which the
    `md` CLI builds its request through.
  - `CallerExtended(Arc<dyn ContextExtension>)` grows the context from the
    caller's retained evidence. Claudine passes
    `InvocationContext`/`DocumentEpoch::compose_context_authority()`.
- The request epoch (`context/authority.rs`, `RequestContextEpoch`):
  - It lives on `PipelineRuntime` and is shared by `clone_for_child`. The root
    seeds it after `extend_context_for`.
  - `render_markdown_transclusion` (and the remote arm) hand each child
    `context_for_source`. That is the parent's snapshot plus the child's own
    `for_document` groups (after the `set` overlay), adopted from the epoch.
  - Every group is captured once per request, under a write lock.
  - A child's group set depends only on its path from the root, never on the
    order siblings resolve in.
- Child compose-cache identity (run-local only; semantic results are never
  persisted, and local transclusion stays run-local even after a
  `ContentPolicy` exists, R18/R36):
  - The key's `context_hash` is the hash of the child's snapshot. The hoisted
    phase hash is reused when the child named no new group.
  - `ComposeResult` records the subtree's context-group closure so the parent
    runtime can `record_context_groups` on a run-local hit.
- User-facing contract: `docs/topics/context-variables.md` (authority, epoch,
  captured absence) and `docs/topics/caching.md` (run-local keys and context hash).
- A captured `null`/`""`/`[]` projection is `Present` and renders normally.
  Only a never-captured group is `NotCaptured`; unknown names keep the
  unknown-variable warning.
- A graph that names no discovery-backed group must capture none. That is
  guarded end to end by
  `request_context_epoch::a_graph_naming_no_discovery_backed_group_captures_none`.
- Authored `ctx:` values never satisfy an uncaptured group.
- A bare-name fallback (`when="repo"`) with an uncaptured group is an undefined
  name, not a missing capture.
- Test fixtures must stay well formed: `fixed_for_testing_with` marks each
  inserted key's group captured. Build a malformed snapshot with
  `with_projection_key_removed`.

## Text Replacement

The `replace:` frontmatter key enables literal string replacement.

```yaml
---
replace:
  PLACEHOLDER: actual value
  VERSION: "2.0"
---
This PLACEHOLDER will become "actual value".
Version: VERSION
```

### Replacement Rules

- Keys must be literal strings (case-sensitive)
- Overlap: longest key wins, then lexicographic order
- Values: scalars only (strings, numbers, booleans, null)
- `null` → empty string
- Non-map `replace` silently skipped
- Single-pass (replacements not re-scanned)
- A value keeps the origin of its leaf: an authored value writes authored
  text (so it can introduce a directive or `{{ … }}`), while a data or
  inherited value writes data

## Interpolation

Expressions between `{{ }}` are evaluated and replaced with values. To render `{{ ... }}` literally instead of evaluating it, use the interpolation-literal syntax `{{{ ... }}}`; the content is never evaluated and composes down to `{{ ... }}`. See `darkmatter/docs/inline/interpolation.md`.

A whole-value `{{ ... }}` target on `::file`, `::code`, or `::url` preserves
typed evaluation. `null` and `""` skip the directive with a typed compose
warning; authored-empty, quoted-empty, mixed, and malformed targets retain
their ordinary parser/path behavior. Page blocks run first, so the recommended
optional-target idiom is condition-aware and warning-free:

```markdown
::block when="file_exists(log)"
::file {{log}}
::end-block
```

### Reads after a command (`BodyProvenance::pending`)

Body interpolation leaves pending every expression (plain or whole-value
target) that calls a read-side function (`remote::calls_read_side_function`,
the read-set list) and starts after the end of the first command site
(`inline::shell_expansion::command_sites`: enabled `::shell` lines and shell
blocks). `PendingReads` rides `BodyProvenance` and drops any read an edit
touches. When pending is non-empty the shell stages interleave
(`phases.rs::run_directives_between_reads`, the `ShellBlocks` arm): before each
command, `inline::interpolation::resolve_pending` evaluates the reads with no
unrun command before them plus those inside the command, then the stage runs
only that command (`StageWindow::First`, `run_shell_blocks_stage_in(first)`);
the first call still pre-reads every directive. Directives all run before
blocks, so a read after a block waits for the block stage; the last enabled
shell stage settles the rest. Structural decisions (page-block and `when=`
conditions, collection gates, sources, callbacks) are not deferred. A command
whose own line held pending reads is prepared with `prepare_refreshed_site`:
under pre-approvals its new bytes run when an exact `shell-commands` rule covers
every segment (or its shape is a member), else `NotPreApproved`. Tests:
`lib/tests/l1/load_data_runtime.rs`.

### Variable Resolution

| Pattern | Description |
|---------|-------------|
| `{{ foo }}` | Frontmatter value |
| `{{ user.name }}` | Nested object path |
| `{{ spec-name }}` | A kebab-case key; `-` joins mid-identifier only before an identifier character, so `a - b`, `4-2`, `foo--bar` stay subtraction and `iteration-1` is a key |
| `{{ fm['foo--bar'] }}` | Bracket access for a key the identifier form cannot spell (`.`, `--`, leading digit, trailing `-`) |
| `{{ fm }}` | A snapshot of the whole effective frontmatter object at evaluation time |
| `{{ fm.build }}` | A frontmatter property by the `fm.*` namespace (a property literally named `fm` is `fm.fm`); missing is `null`, never a fallback. A key named after a reserved root is read only this way: `{{ env }}` is the environment, `{{ fm.env }}` the property. `doc` is an ordinary property name |
| `{{ ctx.today }}` | Runtime context, captured once per request |
| `{{ env.HOME }}` | Environment variable, from the snapshot frozen at capture |
| `{{ current.branch }}` | The same key as `ctx.branch`, observed when this expression evaluates |
| `{{ current_env.HOME }}` | Member `HOME` of an ordinary frontmatter property `current_env` (it was a live-environment root; use `env.HOME`) |
| `{{ file_exists(path) }}` | Read-side function (also `frontmatter`, `markdown_title`, `markdown_body_empty`, `validate_schema`, `absolute`, `relative`); resolves on every surface, both interpolation passes included |
| `{{ find_files('&area/fixes/**/2026-01-01-x/spec.md') }}` | `GlobReference::list_files` in the document's context: every match merged across the prefix's roots, most local first (a bare glob: document folder, then repository root), absolute paths, `[]` when nothing matches. Unfiltered (`_completed/` included). Skipped out-of-tree file symlinks go to the request's `GlobWarningSink` (`dm.glob.skipped_symlink`, drained by the root pipeline); parse/root failures are `ExpressionError::GlobReference`. Use it to see ambiguity, which `%` (most local match) hides |
| `{{ try_frontmatter(file) }}` | `frontmatter(file)` as `{ok, value, error}`: a missing, unreadable, or unparsable file is `ok: false` with the reason instead of failing the composition |

Read-side functions and `fm.*` resolve identically on every surface
(frontmatter both passes, body, `when=`, `$()` ternary condition/branches,
claudine loop). Claudine hook expressions have no frontmatter; they read the
hook payload through the hook-only `hook` root. Every frontmatter surface (both interpolation passes and
the `$()` ternary condition/branch) is local-only, so a remote URL argument
fails loudly there; only body interpolation carries a remote runtime. See
`darkmatter/docs/topics/darkmatter-expressions.md`.

### Path functions: build, keep anchors, report failures

Every path function resolves through `resolve_ctx.rs` (`FileReference` in the
captured request context); never add a second resolver or re-read CWD/home.
Document in `/r/prompts`, repository `/r`:

| Call | On disk | Result |
|---|---|---|
| `absolute("notes.md")` | `/r/prompts/notes.md` and `/r/notes.md` | `/r/prompts/notes.md` (native spelling) |
| `absolute("sub/new.md")` | nothing | `/r/prompts/sub/new.md`: the first candidate, so `absolute` does **not** prove existence |
| `absolute("https://…")`, `absolute("%x.md")` with no match | — | error (URLs are never fetched; a recursive miss has no file shape) |
| `dirname("/r/claudine/x/spec.md")` | either | `/r/claudine/x`: an absolute input keeps its absolute parent, even inside the repository |
| `dirname("sub/x.md")` | either | `sub` (relative input: display form, unchanged) |
| `increment_file_index("/r/claudine/x/review-1.md")` | either | `/r/claudine/x/review-2.md`; the file-index family and `find_*` resolve first, edit the name, and keep an absolute anchor |
| `file_exists("missing.md")` | nothing | `false` |
| `file_exists("~/x.md")` without home, `"../../out.md"` escaping the tree, a locked directory, a denied remote fetch | — | error, never `false` |

So `dirname(absolute(spec)) + '/review-1.md'` stays beside the caller's spec
whether the prompt lives in the repository or outside it.
`darkmatter/lib/tests/l1/path_function_contracts.rs` is the contract table.

### File values: spelling and identity

A resolved local `file` value has two channels (`compose/file_values.rs`):

- **Spelling**: the string in the ordinary `serde_json::Value`. Text,
  comparisons, string functions, serialization, `--frontmatter`, and shell
  placeholders read it. It is the launch checkout's Git-style relative path
  (`sub/mod.md`), else faithful absolute text, computed in one place:
  `ComposeRequest::spell_selected_path` → `context/launch_spelling.rs`
  (`SelectedSpelling::{CheckoutRelative, Absolute}`;
  `LaunchRootAliases::Discover` only for an eager value outside a dry run, so a
  lazy or passive projection never touches the entry). Called from
  `schema_validation.rs::spell_file_value`.
- **Identity**: a `FileValue` (`SelectedLocalTarget`, the selecting
  `FileResolutionContext`, the property it was selected at, the supplier,
  `FileValueMode::{Eager, PlannedLazy}`), bound to the leaf's position by
  `FileValueBindings` (sparse map keyed by `ValuePathSegment` path; JSON
  Pointer through `pointers()`). `EvaluatedValue` pairs the two.

Where bindings live: `ComposeReport::file_values` (the document's effective
frontmatter; never merged from a child), `ComposeOptions::file_values` /
`inherited_file_values` (`adopt_caller_file_values`,
`adopt_inherited_file_values`; the transclusion engine's `passed_file_values`
drops `isolated` keys and swaps in the bindings of keys the parent's live state
rewrote, and `adopt_inherited_file_values` binds only where the child took the
inherited value, so a literal `set=` overlay leaves it unbound;
`directive_file_values` holds a `set.NAME` setter's copied files and the
whole-value copies at any depth of an object `set=` (a `set.NAME` wins its
subtree), filled per directive by `transclusion::bind_setter_files` from the
body interpolation's own evaluation, never a second one: `Evaluator::eval_bound`
returns the `EvaluatedValue` of each `{{ … }}` holding a bound file,
`interpolate_text_deferring` puts it on its `TextEdit::bound` edit, and
`DataRanges` keeps it beside the data run (`bound_at`, carried and dropped by
`after_edits`/`after_splices` like the data, so `resolve_pending` and the
`::map` item frames come for free, and `ComposeReport::body_data` hands it to
pre-flight and the reference graph). A setter carries the run's bindings when
its value (option quotes stripped) is exactly one bound run and the run's
value equals what the directive holds; an object-form leaf is found by
replacing each bound run with a token and parsing the value with
`parser::parse_json5_value`. So any selection (a call in the index, a
condition calling a function, an unused arm, `ctx`) carries the file, and
concatenation, text around a template, and a `{{{ … }}}` literal do not.
Adopted only where the `Input`/`DirectiveSet` source won the path
(`util::prepare_frontmatter_for_compose` records that source at every nested
overlay path too); it and `inherited_file_values` are in the child cache
fingerprint, so equal state text with different files is never shared),
`SharedFrontmatter`'s bindings for lifecycle state (only `insert_evaluated`
binds; every other write drops the bindings under the key), and
`ResolutionContext::{file_values, active_file_value}` for expressions.
Claudine reads `prepared.file_values` and passes them on with
`with_bindings(...)`.

**Document values.** `compose/document_files.rs::DocumentFiles` binds the
document's own eager leaves (and defaults, selected from their declaring
file's context) at every point a leaf gains final text, so no reader runs
first: after caller adoption (`schema_validation::materialize_document_files`),
after each key the interpolation fixpoint stores
(`frontmatter_interpolation::store_resolved`), in `run_with_registry`, and
after frontmatter shell expansion; pre-flight
(`preflight/collect.rs::scan_one_frontmatter`) uses the same hook, so it
approves the bytes composition runs. Each call first prepares the schema's
defaults for the values it sees (`DocumentFiles::prepare_defaults`: the one
engine, `EffectiveSchema::applied_defaults`, on the current frontmatter, so a
default below a list item keeps its index, a container an expression or command
just produced exposes its defaults, and a root-union arm a resolved
discriminator selects supplies its own); one under a key still `pending`, or
whose value is a template, waits. Every prepared default is written, so pass 1
readers see it, except one holding an eager leaf that selects no file, which
is left to `run_with_registry` to insert and attribute; an eager leaf a
default holds resolves from its `AppliedDefault::origin` (the declaring schema
file through `simplified_schema::resolve::default_file_at`, list items and
pattern keys included, else the document). Before the walk judges any arm,
`DocumentFiles::select_default_leaves` selects each such leaf
(`rewrite::eager_leaves_below`: a string leaf some path-reachable fragment,
through references and every union arm, types eager) from that file and puts
its absolute path in the judged instance, with its JSON Pointer bound to the
declaring context in a `CallerOrigins::judging` scope for `match()`, then
`rewrite::retain_selected_defaults` gives back its text to every such leaf the
arm walk (`eager_leaf_changes`, tuple positions included) reaches through no
selected eager `file` arm, repeating until nothing changes, so a string an
unselected file arm types stays a string; the
verdict's judge does the same for its `filled` defaults
(`schema_validation::declared_default_view`), and
`EffectiveSchema::validate_instance` for the defaults it applies itself
(`select_default_files`, so `md schema validate`, DMLS, and Claudine's
pre-validation and status agree). A default leaf whose local reference
selects no regular file from its declaring file (`default_file_operand` →
`DefaultFile::Unselected`: missing, a folder, a resolution failure; a
template or URL is `NotLocal` and judged as any value) keeps its text but its
pointer is still bound to the declaring context, unconditionally (it is not
subject to `retain_selected_defaults`, since a string arm reads only the
text): Simplified Schema's eager `darkmatter-file` format resolves a bound
occurrence from that context (`validate::text_occurrence`, the node's text
address; `reported_occurrence` adds pointer + text for an error holding a
copy), so it fails there and a receiver-side neighbor never satisfies it.
`DocumentFiles` leaves such a default unwritten; the verdict refuses it, so
graph preparation and shell pre-flight stop before following it. `DocumentFiles::record_defaults`
records each as `SourceTier::SchemaDefault` and returns them as
`FilledDefault`s, which the caller marks as data and appends to the
pipeline's `filled_defaults` (the verdict's `authored_view` and default
attribution read them). `DocumentFiles::new` is `None` unless the effective
schema selects an eager file or declares a `default`
(`rewrite::declares_defaults`), so a schema without either pays nothing. A default path is the schema's even
below a container a caller supplied, so it is exempt from the caller-owned
skip. It walks with
`schemas::rewrite::eager_leaf_changes`, which judges arms on the original
instance under `CallerOrigins::judging`. A bound leaf reuses its binding's
spelling (never respelled from text); caller-owned paths, pending syntax,
deferred values, and URLs are skipped, except a caller value that was itself a
template (`schema_validation::caller_template_origins`: holds `{{ … }}` and is
not a `FileReference`, so a `{{VAR}}` reference stays the projection's): the
projection records its mode but resolves nothing, and its evaluated result is
selected here from the caller's origin. The public
`EffectiveSchema::normalize_frontmatter` shares the walk but is text-only
(`make_portable_relative_in_context`) and binds nothing.

**Handoffs.** Every consumer of an already selected value hands on the
binding, never the text: a bound body target and a bound `prologue`/`epilogue`
entry (`transclusion::section_target_text`) are rewritten to the entry's
absolute path in composition, pre-flight, and the reference graph alike;
collection callbacks evaluate tracked (`collection_blocks/engine.rs::call_tracked`,
a dictionary entry's files under `value`); `set.NAME` and object `set=` copies go through
`bind_setter_files` (all three walkers, the body interpolation's bound runs); `as_markdown` before the state is
built seeds the caller-supplied bindings (`NestedComposeSlot::evaluate`).

**Invariant.** Identity belongs to one occurrence, never to a string. Every
move of a value moves its bindings (`select`, `prefixed`, `replace`,
`reindex`); every write replaces or drops the bindings it overwrote, even with
equal text. A plain string equal to a spelling is still plain.

**File operands.** `functions::takes_file_operand` (`absolute`, `relative`,
`file_exists`, `frontmatter`, `try_frontmatter`, `markdown_title`,
`markdown_body_empty`, `validate_schema`, `load_data`, `link`, `code_link`)
reads `bound_operand(ctx)` instead of resolving the text; `dirname`,
`basename`, `join` and `+` work on the spelling. Lifecycle hosts pass the
first operand's binding through `call_function_with_operand`;
`FileValueBindings::operands` substitutes absolute paths for a check that must
address the selected file (transclusion targets, the reference graph,
`md_host::stamp_bound_lifecycle_shells` for pre-flight). A bound target still
goes through the consumer's admission checks and
`SelectedLocalTarget::check_containment`.

**Store rule.** A lifecycle writer of structured data
(`executor.rs::store_file_references`) replaces each bound leaf with
`biscuit_file::reference_for_stored_file(target, destination_context,
planned_missing)`: `sub/mod.md`, else `&/sub/mod.md`, else faithful absolute,
each verified by reading it back from the destination. No candidate →
`EffectError::UnrepresentableFileReference` →
`system/file/unrepresentable-reference` (`destination`, `property` as JSON
Pointer, `reference`), before anything is written. Tests:
`darkmatter/lib/tests/l1/file_value_{effects,reads,transclusion}.rs`,
`darkmatter/cli/tests/l1/file_value_cli.rs`. User docs:
`darkmatter/docs/inline/schema-validation.md` (§ "Schema-selected `file` value
materialization") and `darkmatter/docs/topics/side-effects.md`.

How text becomes an AST — scanning, lexing (including the `-` identifier
rule), the grammar ladder, the failure table (every full-document surface is
fatal), and what DMLS checks — is in `darkmatter/docs/topics/parsing/`. The
`dm.*` code-sharing rules are in `darkmatter/dmls/docs/diagnostics.md`
(§ "`dm.*` registry rules").

### Undeclared properties (`interpolate/undefined-untyped` or `condition/undefined-untyped`)

A well-formed root that resolves to nothing is an absent document property
(`null`, renders empty), and a full-document compose reports it as an advisory
once per root per source document
(source `darkmatter.expression`, `path` and `line_number` set, location also
in the Prose-escaped message because `md` and Claudine render only the
message). The moving parts:

- **One classifier.** `expression::absence::AbsenceScope` is threaded through
  `evaluate_expr`, so observation follows evaluation. An unchosen branch or a
  short-circuited operand is never read, so it never warns. Handled
  (intentional-absence policy, never a presence proof): a fallback primary
  (and every operand of a primary `a || b || "d"` chain), a ternary
  condition, and a direct argument bound to a parameter declaring `| null`,
  whatever the function returns, of a call that is not itself another
  non-logical call's argument (`AbsenceScope::call_argument` →
  `FunctionRegistration::handles_absence_at`, per argument, every overload
  taking that many arguments). Also handled: a
  read the shared branch facts prove present — the scope carries a
  `TypeScope` (`TypeScope::assume`, computed only when observing): a ternary
  branch gets its own side of the condition, an `and`/`&&` operand the earlier
  operands' true side, an `or`/`||` operand their false side;
  `TypeScope::guards_path_or_ancestor` covers the proven path and below, never
  a sibling. "Direct" is strict: `x == 1 ? …`, `!x`, `is_empty(lower(x))` all
  warn (the inner call is `is_empty`'s argument, so it handles nothing;
  `AbsenceScope.consumed_by_call`, never the return type), `lower(x)` and
  `is_null(x) && y` do not (`and`/`or` are operators), and
  `x ? "a" : x` warns for the false branch.
  `when=` and `$()` ternary conditions are gates, not absence checks: a bare
  unknown `when="x"` warns.
- **No function-name list.** Absence handling is decided by declared types
  only, so a host function with a `| null` parameter is handled like a
  built-in. `unknown_identifier_warning.rs::absence_handling_names_no_function`
  fails if a named predicate group comes back.
- **Observation is opt-in.** `evaluate`/`evaluate_condition`/`Evaluator::eval`
  are unchanged; surfaces call `evaluate_observed`,
  `conditions::evaluate_condition_observed`, or build the `Evaluator` with
  `.observing_missing_roots()` and drain `take_missing_roots()`. The `()`
  observer compiles the check away.
- **Candidates come from the binding classification.** Only a read that
  resolves as `ResolvedBinding::Document { value: None }` is observed; a
  namespace or a global never is. Reserved roots and `null` (which the grammar
  has no literal for) are skipped. A bare runtime-context name such as
  `branch` is a document property and is reported.
- **Candidates, not warnings.** Surfaces push `UnknownRootCandidate`s onto
  `ComposeReport` (first read per root only, through the hash-backed
  `UnknownRootCandidates`, whose root set is private so it cannot drift from
  the list; `report.rs`'s identity-work counter pins O(1) per read).
  `unknown_identifiers::reconcile`
  runs once per document just before `attribute_to_document`. It drops roots
  that are keys of the final state, a caller input record, or the effective
  schema
  (`EffectiveSchema::declares_top_level_property`: `properties`,
  `patternProperties`, union/`allOf`/`if` arms, local `$ref`), then emits.
  A discovery pass drops its candidates. A required-but-unset root never gets
  here: schema validation fails first.
- **Lines are provable or absent.** Body spans project through the
  `BodyOrigin` edit map (see [Error Handling](#error-handling)), then a
  unique-occurrence match. `::block`/`::file when=` lines are body-relative,
  so the stage converts them with `unknown_identifiers::directive_locus` before
  rewriting the body. Frontmatter reads locate at their top-level key.
- A whole-value directive target is not observed. A null `::file {{ x }}`
  target already warns as a skipped nullable target, and a second warning
  would duplicate it. A path template target (quoted or not) is evaluated
  from its decoded token, so `evaluate_inclusion_target` places its reads
  with `Evaluator::set_scan_site` (`ScanSite::At` the token's content, or
  `Within` the token when an escape changed it): its undeclared reads join
  the body pass's in document order (`TargetRoots`, merged by
  `rewrite_body`), and the target pass's blocking guard judges them.
- **One target evaluator.** `directive_targets::evaluate_inclusion_target`
  owns a `::file`/`::code`/`::url` target slot: it reads the quote-decoded
  token, so `"{{ x }}"` is a typed whole value like `{{ x }}`; a template is
  rendered as text; a dry-run-unavailable value is
  `EvaluatedDirectiveTarget::Deferred(reason)`. The early target pass
  (`rewrite_directive_targets`) evaluates every authored target that holds an
  expression, whole value or template, quoted or not; a template rendered
  in place by the body pass could close its token at a value's quote. A
  concrete value is written
  back as one data token (`encode_target_token`), and the strict parser takes
  the options' start from the cursor's target end, so a value cannot add an
  option or directive. The skipped-target warning is placed at the authored
  token.
- **Authored inclusion index.** `AuthoredBody::inclusion_sites()` (lazy, one
  scan per authored text, shared by every body version) lists each authored
  inclusion's target and own `when=` spans and its enclosing guard regions
  (`when=`, or a selecting `::filter` predicate / `filter=` / `while=` /
  `until=`). `inclusion_at(current, keyword)` finds a copy's site; query with
  `ComposeOptions::inclusion_operations()`, which keeps the composing
  request's operations when discovery (`BodyInclusionMode::Discovery`) or
  reference preparation (`References`) narrows its own.
- **Guarded targets are read late (composition and references).** In
  `Compose` and `References` mode `directive_targets::inclusion_reach` marks
  each guarded body inclusion `Late` (or `Unchecked` inside a block a dry run
  could not decide, from `BodyProvenance::unchecked`). Both interpolation
  passes leave a late target's token as written; `prepare_block_transclusions`
  evaluates it with `inline::interpolation::evaluate_late_target` only after
  its own `when=` holds (enclosing guards already pruned it). The reference
  walker (`reference/graph.rs::build_node`) does the same per directive:
  skip `BodySites::unchecked` ranges and guards reading a pending command
  output, evaluate the own `when=`, then read the late target with
  `evaluate_late_target`; an absent or deferred target records no reference.
  An `Unchecked` inclusion is kept as written and never read. Late resolution
  requires the token to end at whitespace; an unquoted token runs through its
  `{{ … }}` segments to the next whitespace outside one, so `{{a}}/b.md` is
  one late token.
- **Constant-false guards warn in composition only.** A reached `when=` goes
  through `conditions::ConditionSite::evaluate_gate`; with `AuthoredGuards`
  (built only in `Compose` mode) a false condition that reads nothing
  (`is_constant` over the spanned parse: a lowered `&&` call spans from its
  first operand, an authored `and(…)` does not and is a call; the authored
  value is compared after `decoded_value` decodes its quoted escapes) and
  guards an authored inclusion reports one
  `condition/always-false` per authored condition per document composition
  (`ComposeReport` dedup set, reissued on a child cache hit).
- **Discovery judges a guarded target by its complete target.** In
  `Discovery` mode each guarded target token (`walk_guarded_targets`, with
  its authored site) is judged whole, once per pass, by
  `judge_guarded_target` in the passes' span selection: it is left as
  written (every expression of it) only when a whole value is `null` or
  `""`, an expression reads a collection local its unexpanded region binds
  (`collection_blocks::scopes::body_bindings`; the expanded copies judge it
  per item). An absent property reads as `null` and never errors, so a
  missing root is never taken as a failure's cause: a template whose segment
  is `null`/`""` (absent or not) is rendered (empty text) and walked, a
  whole value that reads one but is concrete is that value, and an
  evaluation that fails after reading one is judged by its typed error like
  any other. A failure with an excusable typed cause also leaves the token
  as written (`excusable_target_failure`, at the retry in
  `rewrite_targets_guarded`/`rewrite_body`: a `NoMatch` file reference,
  `load_data`'s included, `Unavailable`, `ObservationPending`; a
  `Callback` judged by its source), as does a late read waiting on a
  command. Each such token, and each rendered template one of whose
  segments was `null`/`""` (`{{ dir }}/notes.md` → `/notes.md`, no URL), is
  an `ExcusedTarget` (authored target start plus decoded complete target)
  in `ComposeReport::excused_targets`; `collect_document`'s `guarded_miss`
  passes over a guarded `NoMatch`, or a resolution failure of a guarded
  directive an entry names by site and equal target, never by substring.
  Every other failure (malformed data, parse, type, a malformed literal
  target, a failing existing child) stays fatal.
  Discovery still reads every existing child whatever its guard, so its
  commands are offered; a child that appears later meets normal approval, and
  a repeated (`::map`) copy must match the frozen graph even when it has no
  edges.

### Call advisories in a guarded target

A call warning (never a category 5 rejection) whose span lies in a target the
body passes leave as written (`InclusionReach::Late`, computed by
`call_precheck.rs::hold_guarded_target_advisories` through the same
`directive_targets::inclusion_reach` on the authored body) is held out of the
upfront warnings and the precheck's `policy.blocking` check, keyed by
`LateTarget::authored` (the token's authored-body start), in
`ComposeReport.held_advisories` (per document, never merged from a child).
The transclusion engine's `Late` branch calls
`report.deliver_held_advisories(late.authored)` before its `watch.check`, so
`--deny` stops at reach, before the target runs; the entry is removed on
first delivery, so collection copies warn once per site. The reference graph
(`build_node`'s `Late` branch) moves them into `earlier_warnings` only for a
reached target; approval discovery (`passive_warnings` truncation) never
sees them. Guard conditions and non-target `{{ }}` stay upfront. Tests:
`lib/tests/l1/guarded_inclusion.rs::held_advisory_*`,
`cli/tests/l1/compose_call_warnings.rs::a_*guarded_target*`.

### Undeclared members (`interpolate/undefined-untyped` or `condition/undefined-untyped`)

The verdict is the shared classifier ([expressions.md](expressions.md),
"Undeclared member check"); composition adds only **reachability**: a
warning exists where the precheck found a candidate *and* the evaluator
reached that selector. Never emit from a static scan alone.

- **Candidates.** `call_precheck.rs::check_document(&SiteSchema)` returns
  `(warnings, MemberCandidates, HeldAdvisories)`, computed once per document under the
  prepared schema (template while slots are pending), at every surface it
  call-checks. `ComposeReport.member_candidates: Arc<MemberCandidates>` is
  per document, never merged from a child report.
- **Reach.** A `MissingRootObserver` with `OBSERVES_MEMBERS` records each
  selector node at entry (`member_read`); `absence::Observation { roots,
  reached, addresses }` turns addresses into ordinals
  (`member_check::reached_ordinals`, mirroring `spanned_nodes` on the
  span-erased tree). The `()` and `Vec<MissingRoot>` observers are unchanged.
- **Join** (`compose/member_sites.rs`). `MemberSiteKey` is the authored site:
  `body` (offset projected through `BodyOrigin`, so `::map` copies and repeat
  includes share it), `leaf` (frontmatter key path + `{{` offset in the
  value), `shell` (a `$( … )` ternary piece by role). `MemberCandidates::warnings`
  also requires the evaluated text to match the candidate's
  `AuthoredExpression`: the trimmed authored text, or that text with each
  `{{ }}` placeholder lying inside one string literal filled by text free of
  that quote and `\` (token structure, hence ordinals, unchanged). Any other
  rewritten text never inherits a candidate. Warnings collapse by identity in the report: one per
  authored site, two same-spelled sites stay two.
- **Routing per surface.** Interpolation: `Evaluator::with_member_sites(candidates,
  MemberFrame::Body | Leaf)` (`set_member_leaf` per frontmatter leaf), warnings
  appended right after `eval` so the next `before_eval` sees them; the
  discovery pass installs none. The directive-target pass and
  `evaluate_late_target` install `MemberFrame::Body`; a template target's
  decoded spans are shifted by `ScanSite`, and a whole value (`ScanSite::Within`)
  reports no member read. Conditions
  (`::block`, `::file`/`::code when=`): `BodyMembers`; a transclusion re-checks
  its `ReportWatch` before composing the child. Collections:
  `Execution::with_members`; callbacks run behind `&self`, so their warnings
  wait in a `RefCell` and are flushed before the next gate's stop and at the
  end (failure included). Frontmatter `$( … )`: `ShellMembers`; the condition
  and chosen value branch are joined, and the stage's check hook runs before
  any command. A `{{ }}` in a `$( … )` piece (or a `::file`/`::code` `when=`, filled
  by body interpolation first) is its own interpolation site; the piece's
  other selectors keep their candidates through the in-string match above.
  The precheck lists a ternary's pieces with
  `FrontmatterShellTernary::member_pieces`, which drops a piece whose
  placeholder is outside a string; DMLS inventories through the same call.
- **Not covered:** whole-value directive targets (nullable-target warning
  instead), lifecycle stacks, `expression`-typed frontmatter values (DMLS
  only), discovery passes, standalone unobserved evaluators.
- **Pending schemas.** Composition resolves the schema before any expression;
  a passive `SlotSession` fails with `internal/bug` before any member
  warning exists. Only DMLS reports from an unresolved template.
- **A failure keeps what was read before it (all warning families).** A
  stage that collects warnings hands them to the report before it propagates
  an error: `LocatedInterpolationError::warnings` (body and frontmatter
  `{{ }}`, directive targets; `LocatedFrontmatterError::warnings` across
  leaves and keys) and `execute_frontmatter_shell_expansion_into`'s
  `warnings` out-parameter; a condition (`::block`, collection gate,
  `::file`/`::code` `when=`) records its observation before returning its
  evaluation error. A failing ternary piece reports its own members (the
  selected branch is unknown). A policy stop already carries its warnings,
  so they are not added again. `md compose` runs a passive reference check
  first, which reports no member warning: an expression failure it reaches
  (a body or frontmatter `{{ }}`, a `::block` condition) fails the run
  before composition, without them.

### Context Values (`ctx.*`)

Context is captured once per compose run and reused across the full document
graph. Capture is **demand-driven**: only groups whose variables are actually
referenced in the document are captured, and within a captured group all
properties are computed.

| Key | Description |
|-----|-------------|
| `ctx.now` | ISO 8601 local datetime |
| `ctx.now_utc` | ISO 8601 UTC datetime |
| `ctx.utc` | Alias for `now_utc` (backward compat) |
| `ctx.today` | Local date (YYYY-MM-DD) |
| `ctx.yesterday` | Yesterday's date |
| `ctx.tomorrow` | Tomorrow's date |
| `ctx.day` | Day of week (Monday, etc.) |
| `ctx.dow` | Alias for `day` (backward compat) |
| `ctx.day_abbr` | Abbreviated day (Mon, etc.) |
| `ctx.year` | Current year |
| `ctx.month` | Month number (01-12) |
| `ctx.month_name` | Month name (January, etc.) |
| `ctx.month_name_abbr` | Abbreviated (Jan, etc.) |
| `ctx.day_of_month` | Numeric day of month |
| `ctx.day_of_month_suffixed` | Day with ordinal suffix (1st, 2nd, etc.) |
| `ctx.time` | Time in hh:mm AM/PM format |
| `ctx.time_military` | 24-hour time |
| `ctx.timezone` | Timezone abbreviation (e.g., PDT) |
| `ctx.timezone_offset` | UTC offset (e.g., -0700) |
| `ctx.timezone_iana` | IANA timezone (e.g., America/Los_Angeles) |
| `ctx.season` | Meteorological season (Spring, Summer, Fall, Winter) |
| `ctx.timestamp` | EPOCH timestamp in seconds |
| `ctx.timestamp_ms` | EPOCH timestamp in milliseconds |
| `ctx.repo` | Repository name; null if not in a git repo |
| `ctx.repo_root` | Absolute path to repo root; null if not in a git repo |
| `ctx.is_monorepo` | Whether the repo is a monorepo |
| `ctx.package_root` | Absolute path to current package root; null if not in a package |
| `ctx.current_package` | Current package name; null if not in a monorepo package |
| `ctx.current_package_area` | Current package area; null if not in a monorepo area |
| `ctx.area` | Scope name (package or area); empty string at root |
| `ctx.area_description` | Human-readable scope description |
| `ctx.current_packages` | `string[]` of packages under CWD (`name (relative)`) |
| `ctx.depends_on` | `object[]` of internal dependencies (`{ package, dependencies }`) |
| `ctx.used_by` | `object[]` of internal dependents (`{ package, users }`) |
| `ctx.packages` | `string[]` of package names |
| `ctx.package_areas` | `string[]` of package area names |
| `ctx.dirty_files` | `string[]` of dirty file paths |
| `ctx.staged_files` | `string[]` of staged file paths |
| `ctx.untracked_files` | `string[]` of untracked file paths |
| `ctx.dirty_packages` | `string[]` of dirty package names |
| `ctx.staged_packages` | `string[]` of staged package names |
| `ctx.current_package_has_dirty_files` | Whether current package has dirty files |
| `ctx.current_package_has_staged_files` | Whether current package has staged files |
| `ctx.programming_languages_in_repo` | `string[]` of unique languages; null if not in a repo |
| `ctx.programming_language` | Context-sensitive primary language |
| `ctx.package_manager` | Context-sensitive package manager |
| `ctx.docs_readme` | `string[]` of README paths, scope-filtered |
| `ctx.docs_blast_radius` | `string[]` of docs with blast_radius frontmatter |
| `ctx.docs_drift` | `string[]` of docs at risk of drift |
| `ctx.docs_skill` | Repo-relative path to best matching SKILL.md; null if none |
| `ctx.os` | "Windows", "macOS", or "Linux"; null for other |
| `ctx.os_distro` | Linux distribution name; empty on macOS/Windows |
| `ctx.os_package_manager` | Primary system package manager |
| `ctx.os_version` | Operating system version |
| `ctx.memory_total` | Total system memory in bytes |
| `ctx.memory_used` | Percentage of memory currently used |
| `ctx.memory_avail` | Available memory in bytes |
| `ctx.cpu_cores` | Number of logical CPU cores |
| `ctx.cpu_arch` | CPU architecture (e.g., aarch64, x86_64) |
| `ctx.gpu` | GPU device name(s), comma-separated; null if none |
| `ctx.agent` | Executing agentic CLI name (from `AGENT` env var); defaults to `"unknown"` |
| `ctx.model` | Active model identifier (from `MODEL` env var); defaults to `"default"` |

All date/time variables have `_utc` variants (e.g., `today_utc`, `day_utc`,
`year_utc`). Week boundary variables are also available:
`start_of_week_sun`, `end_of_week_sun`, `start_of_week_mon`, `end_of_week_mon`
(plus UTC variants).

List-valued variables (`string[]` / `object[]`) are real arrays. A bare
`{{ ctx.foo }}` embedded in text renders an array as **compact JSON**
(`["a","b","c"]`, and `[]` when empty); `as_json(ctx.foo)` is the explicit
spelling of that default. For other shapes use the list-formatting functions:
`as_csv`, `as_tsv`, `as_space_separated`, `as_line_separated`,
`as_unordered_list`, `as_ordered_list`, `as_json`, and `as_json5` (the
Markdown-list renderers auto-nest nested arrays and the `depends_on` /
`used_by` object shape). The former `_list` twin variables (e.g.
`ctx.dirty_files_list`) are removed — use `{{ as_unordered_list(ctx.dirty_files) }}`.

Only a value embedded in _surrounding text_ is stringified. A frontmatter value
whose entire trimmed content is one span (`path: "{{ ctx.packages }}"`) still
resolves to a typed array, as do loop mutations over a single typed span and
typed dynamic sequence sources.

**Migration.** A bare `{{ ctx.foo }}` used to render newline-joined. Documents
that relied on that move to `{{ as_line_separated(ctx.foo) }}`, which is
unchanged, or to whichever explicit function matches the intent —
`as_unordered_list` for Markdown bullets, `as_csv` for a prose list, `as_json` /
`as_json5` when the structure is the point.

Full specification lives in `darkmatter/docs/topics/context-variables.md`.

### Fallback Expressions

```handlebars
{{ color || "unknown" }}
{{ primary || secondary || "default" }}
```

Uses first truthy value, or the fallback.

### Recovering from read failures (`try`)

Every surface that evaluates expressions (body and frontmatter interpolation,
`::block`/`when=` conditions, transclusion targets, map/filter callbacks and
predicates, shell-template expressions, schema slots) gets `try` from the one
evaluator, `expression/mod.rs::evaluate_recovery`; lifecycle operands use
`lifecycle/executor.rs::call_recovery` (see [lifecycle.md](lifecycle.md)).
Never add a surface-specific recovery. Discovery passes (the reference check,
approval discovery) never pick the fallback for a read they cannot perform:
a remote read without remote permission is `FileRefFailure::RemoteNotEnabled`
(`DataError::is_deferral`), which is not recoverable, so it propagates as the
usual lenient deferral, the expression is kept, and composition loads the real
value. A discovery-time fallback must never be frozen as the final value.
Static dependency and approval collection walk both arguments. Behavior:
[Recovering from read failures](../../../darkmatter/docs/topics/darkmatter-expressions.md#recovering-from-read-failures).

### Ternary Expressions

```handlebars
{{ active ? "enabled" : "disabled" }}
{{ count > 0 ? "has items" : "empty" }}
```

### Comparison Operators

- `==` - equality
- `!=` - inequality
- `>` - greater than
- `>=` - greater than or equal
- `<` - less than

`==`/`!=` are strict (same runtime type and value; `5 == "5"` is false, a
missing value equals only `null`). The ordering operators convert numeric
strings to numbers.

### Helper Functions

```handlebars
{{ length(name) }}           // String length
{{ length(items) }}          // Array length
{{ length(data) }}           // Object key count

{{ number("42") }}           // Parse string to number
{{ number(x, -1) }}          // With default on failure

{{ round(3.7) }}             // Round to integer (4)
{{ round(value, 0) }}        // With default

{{ link(fm.path) }}          // Markdown link using relative text and absolute destination
{{ link("https://example.com", "Example") }}  // Link with explicit description
{{ code_link(plan) }}        // Same link, text as inline code: [`plans/foo.md`](/abs/plans/foo.md)
{{ code_link(url, "a]b") }}  // Code-span text is literal; never wrap {{ link(x) }} in backticks
{{ has_skill("rust") }}      // true when a skill directory exists in user or local roots
{{ has_local_skill("rust") }} // true when a skill directory exists in local roots only
```

### `interpolate=` on `::file` / `::url` (internals)

- One validator, `directives_api::parse_interpolate_value(decoded,
  was_quoted)`, serves the parser and DMLS: unquoted `null` is the default,
  boolean words go through `simplified_schema::numeric::parse_boolean_word`,
  a quoted `"null"` and anything else is a located `ParseDirective` error.
  `::code` never intercepts the key (unknown-option warning, unvalidated).
- `BlockOptions.interpolate` stores the resolved local value (`true` for
  absent/`null`/true words). `BlockOptions::default()` is hand-written so
  prologue/epilogue children inherit rather than disable.
- `ComposeOptions.prose_interpolation` (`ProseInterpolation`, crate-private,
  never set by a root request) is folded only by
  `transclusion::effective_prose_interpolation`, inside
  `engine::directive_child_request`, which also applies the directive's
  `replace=` one-off map and parent-wins mode. Every included child's request
  comes from it: `inherited_child_options`/`markdown_child_options` (local
  `::file`, prologue/epilogue, `as_markdown`) and `remote_child_options`
  (remote `::file`/`::url` and remote prologue/epilogue), on the execution,
  preflight, and reference-graph paths alike. The graph builds `::file`,
  prologue, and epilogue children with `markdown_child_options` and the
  parent's prepared effective state, and evaluates `when=` from the prepared
  (resolved) frontmatter; only `::toc-linking` targets and fragment targets
  outside the graph use `accepted_child_options`, which inherits no state and
  clears the inclusion's replacement inputs. A child path that bypasses these
  helpers disagrees with composition. `inherited_child_options` drops
  every key in the parent's isolated set (`schemas/isolated.rs`): the
  sticky union of the baseline's (`darkmatter_baseline_isolated_keys()`,
  always unioned, even without a configured baseline), each matched
  trigger's (read before the merge prunes it), and the document
  `$schema`'s, memoized per document by `PreparedSchemas::isolated_keys_for`
  (a non-assembling path: `DarkmatterSchemas::isolated_keys_for`). The
  execution path passes it directly (`phases.rs`, `nested.rs` caller
  state); preflight and the reference graph read
  `ComposeReport.isolated_keys`, set only on inline-pre passes beside
  `body_data`, falling back to the baseline set. Data defaults
  (`ComposeOptions::with_data_defaults`) are applied by
  `util::apply_data_defaults` after setters and before the caller
  projection (all three preparation sites), their winners displace the
  caller records (`schema_validation::caller_input_records`), and
  `directive_child_request` clears them for every child. A caller's live
  state (`ComposeOptions::with_inherited_frontmatter`: ordered values plus a
  path-indexed `ValueSources`) and `external_state` both go through
  `util::merge_underlay`, the one child-first merge, inherited state first.
  Every winner is recorded where it is chosen through
  `Markdown::record_value_source` (the two merges, the directive `set`
  overlay, `--set` and data overrides, `apply_setter_plan`,
  `apply_data_defaults`, `schema_validation::insert_defaults`) and exported
  as `ComposeReport::value_winners()`; a host names an override key's tier
  with `with_value_tiers`. An inherited string from another file's context is
  projected as a caller value (`util::inherited_leaves` →
  `caller_input_records` for a whole key, `CallerInput` leaves below one).
  `directive_child_request` clears the inherited input for every child, so a
  local child takes the parent's composed state less its isolated keys and a
  remote child takes nothing; `ComposeReport::isolated_keys()` is also set
  for a root document. Both identity encoders hash the inherited values and
  each source path's file context, never the supplier or tier. A
  `::toc-linking` target's prepared
  headings are never the authority for the anchors it generates: like
  composition, `graph.rs::generate_toc_link_references` links raw headings,
  and records those slugs per generated reference id and target (copies of
  one holder share ids; `PreparedHeadingSnapshot::record_toc_reference`);
  fragment validation
  checks those references against them (`toc_slugs_for`), while authored
  links (including literal prologue/epilogue links, which also carry
  `toc_synthesized`) keep the prepared headings. Both identities hash the actual child
  request: the composed-child cache key in `render_markdown_transclusion`
  combines `cache::hashing::options_hash` of the child request with the
  parent's (so a self-inclusion never waits on its own in-flight entry), and
  the preflight `visited` dedup (`collect.rs::visited_key`) takes the child
  request's `compose_cache_fingerprint()` and adds the starting-frontmatter digest and the
  `InheritedDiscovery` digest, so one child reached under two settings,
  value sets, or replacement maps is walked under each, and an ancestor
  marker (`\0walking`) ends a self-inclusion whose values change on every
  level.
- Every inclusion prepares its own graph node, and `NodeId` names a prepared
  copy, not a file: `ReferenceAnalysisRuntime::prepared_copy_id` gives a copy
  whose references or insertions differ from every earlier copy of the file
  `{path} (n)`, and an equal copy the first equal copy's id. Insertions select
  children by that id (flattening, followed JSON, file tree, Mermaid/DOT); the
  file tree attaches an issue's label only to the record it describes
  (`ReferenceIssue::describes`: reference id, `included_via` trail, and
  target), because `::map`/`::filter` copies from one directive line share
  both id and trail.
  Source identity (`source_to_id`, canonical path) stays the key for raw
  loads, the dependency manifest, cycle detection, and prepared heading
  slugs. Never select a prepared child by its source.
- A directive's `set` overlay is applied by one function,
  `transclusion::apply_directive_set_overlay`, on every path that loads an
  included child: local and remote (`RemoteFile`) execution, the preflight
  walk's local and remote branches, and the reference graph's `::file`
  child. Every path also records the overlay's data leaves from
  `child_inherited_origin(..).frontmatter_data` (a remote or graph child
  replaces the parent's, which describe the parent). Prologue/epilogue and
  `as_markdown` children have no directive `set`; `::toc-linking` accepts
  none; the graph never fetches a remote child. It is in both identity encoders; `parameters_identity` and the `compose:`
  child cache key also carry it, so a normal and an `interpolate=false` use
  of one file never share a composed result.
- Suppression reads one classifier,
  `interpolation::active_inputs::{active_input_ranges, mask_prose}`: an
  authored directive line from its keyword on (whole line, because the
  directive tokenizer splits a target like `./{{ lang }}.rs`), a
  `::disclosure`/`::details` line's option values, and a `::shell-block`
  body are active; everything else, code blocks included, is prose. Body
  interpolation (`inline::interpolation::run_stage`) declines non-active
  spans through its `SpanSelection` (a declined literal token is not a
  failure, a declined `{{{ … }}}` keeps three braces) and ignores
  `interpolate_code_blocks`. The passive surfaces take the same flag: the
  call precheck's body scan, `ContextRequirements::for_document_with`,
  `DeferredCapabilities::for_document_with`,
  `remote::discover_remote_urls_from_expressions_with`, and the preflight
  walk's `authored_expressions` (ICMP and `as_markdown` literals). A masked
  body has lost its Markdown structure: scan it plain, never with
  code-region detection. `ComposeOptions::prose_enabled()` is the read.

### Code Region Protection

Inline code spans (single backticks) ARE interpolated — the common
templating pattern `` `var_{{ phase }}` `` works without any opt-in.

Fenced and indented code blocks are skipped by default to preserve
literal code samples. Set `interpolate_code_blocks: true` (frontmatter)
or call `ComposeOptions::with_interpolate_code_blocks(true)` to opt
fenced blocks back into the scan.

```markdown
Inline: `{{ evaluated }}`             # always interpolated

```
{{ not_evaluated_by_default }}        # skipped unless opted in
```
```

### Braces Inside String Literals

A quoted literal inside an expression is inert text, and every surface is
single-pass: `{{ "in {{ area }}" }}` emits the braces as literal text in the
body, in mixed frontmatter strings, and on the whole-value path alike.
Claudine lifecycle values are refused before launch.
Build strings with `+` (`{{ area ? "in " + area : "at root" }}`), which works
on every surface. `lint_expression` / `lint_spanned`
(`compose::expression::lint`) find the defect in authored source and return a
proven-equivalent `+` rewrite. `is_whole_value_span` is the shared syntactic
classifier, and the caller decides whether its surface is single-pass. See
`darkmatter/docs/inline/interpolation.md#braces-inside-string-literals`.

### Where an expression ends

One rule, owned by `simplified_schema::expression::scan`: a `{{` expression
ends at the quote- and brace-balanced `}}`, but only when that span parses
and the old first-unnested-`}}` span does not; otherwise the old span (kept
as a private fallback) wins, so no span that parsed before changes. That is
what lets `{{ load_data(f, "{a: {b: string}}") }}` work. Editors use
`expression_region_at(text, offset, excluded)` (same lexical rules, no parse
gate, open regions allowed). Every other end detector routes through these:
DMLS `overlay` `completion_partial` and the `dsl`/`frontmatter` providers,
`mask_interpolations`, `protect_interpolation_expressions`, and Claudine's
`whole_value_span` (old rule first, the scanner as fallback) and
`SpanScanner` (scanner ranges are opaque). Literal (`{{{ … }}}`) and token
openers keep their old closing rule. Never add a private `rfind("{{")` or depth scan. See
the `simplified-schema` skill's "One `{{ }}` closing rule".

### Escaping an Opener

`\{{` (an odd run of backslashes before `{{`) and `\{\{` are not spans in any
scan mode. An even run (`\\{{`) escapes itself, so the span stays active.
Compose keeps every backslash, and the Markdown renderer resolves the escape.
Use it for prose that quotes Handlebars, Jinja, or similar syntax. Use
`{{{ … }}}` when the composed output itself should contain `{{ … }}`.

### Inserted Text Is Data

Every authored span is scanned **once**. Produced text is data and is never
scanned again for `{{ … }}`, `{{{ … }}}`, a whole-value `$( … )`, or a body
directive. Produced text is:

- an expression result, including a file read such as `frontmatter(log, 'k')`
- shell output (frontmatter `$( … )`, `::shell`, `::shell-block`)
- a `{{{ … }}}` escape's result
- a data override (`with_data_overrides`, a `Data` override layer)
- a decoded literal token
- the composed values a parent hands to a transcluded child (via
  `child_inherited_origin`, which joins the child cache key)

Origin travels beside the value, never inside it. `compose/value_origin.rs`
holds it for frontmatter: crate-private `DataPaths` (leaf paths) inside
`FrontmatterProvenance`, which also snapshots the authored top-level strings.
For the body, `body_origin::DataRanges` holds it inside `BodyProvenance`,
which every body stage carries. `interpolate_text_in` scans the masked view
once and converts literals in the same scan. `MAX_INTERPOLATION_DEPTH`, the
rescan loop, and `ExpressionOrigin::Generated` no longer exist. Do not
reintroduce a later stage that scans assembled text: a new scanner takes
`Option<&DataRanges>` and reads `parse_utils::structural_view`, and a
directive counts only when its line break, prefix, and keyword are authored.

**Intentional behavior change (no fixed point).** Interpolation used to
rescan inserted text until it stopped changing. Now:

```yaml
---
area: claudine
note: "fixed {{{ area }}}"
---
Body: {{ note }}
```

composes to `Body: fixed {{ area }}`, where it used to print
`Body: fixed claudine`. An authored template that relied on the rescan must
be rewritten at the source. Write adjacent authored spans
(`{{ a }}{{ b }}`), or concatenate with `+` inside one expression.

**Origin-aware guards.** Each guard judges authored syntax, never data. Do
not reduce one to a raw string check on flattened text.

- **Shell shape.** Frontmatter `$( … )` is a shell candidate only when the
  key's **authored source** is a whole-value `$( … )`. The single predicate is
  `FrontmatterProvenance::is_authored_shell_candidate` (crate-private). The runtime scan, the
  pass-2 deferral, preflight collection, `pending_shell_literals`, and the
  dynamic-shape detector all use it, whether or not shell expansion is
  enabled. Interpolation may supply arguments but never create the command
  shape.
- **Post-expansion leak guard.** `validate_no_whole_value_shell_leak` skips
  data paths, so shell output that looks like `$( … )` stays data.
- **Body commands.** `data_changed_shape`
  (`shell_expansion/parser.rs`) compares a command with its masked twin. Data
  may not supply the executable, an action, an operator, or a redirection.
  In a `::shell-block`, data may not split or join commands either.
- **Strictness.** Authored unresolved whole values keep their strict error,
  and mixed text keeps its lenient warning.
- **Known gap.** A `::file … when="{{ cond }}"` condition built from data is
  still evaluated.

**Overrides and attribution.** `with_set_overrides` (`md compose --set`,
`key=value`) values are **authored templates**, because a person typed them.
`with_data_overrides` values are inert and apply after set overrides, so a
key present in both is data. `with_override_layers([OverrideLayer::authored(..),
OverrideLayer::data(..)])` folds ordered layers, and each top-level key takes
the origin of the last layer that supplied it. It replaces both earlier
setters. When a frontmatter interpolation fails on a key a `--set` override
supplied, `attribute_frontmatter_failure` reports it as
`SourceRef::Supplied` naming ``a command-line override (`--set`)``, not the
document. See [errors.md](errors.md#origin-attribution).

**Literal tokens.** A frontmatter string stored as
`"{{!data:v1:<base64url>}}"` is data on disk (the codec is in
`markdown::literal_token`, covered in [frontmatter.md](frontmatter.md#literal-tokens)).
Pass 1's `decode_authored_tokens` pre-pass decodes each whole authored leaf
at any depth once and marks it data. It is fatal even in best-effort
preflight. `ExpressionFinder::scan` reports tokens in
`ExpressionScanResult::tokens`, never as expressions. A token anywhere else
is `ExpressionError::MalformedLiteralToken`, which is authoring-fatal under
every policy and located by line and column:

- a token in mixed text
- a token with padding
- a token in the body
- a token inside an expression's string literal

Keys in `exclude_keys` (Claudine's lifecycle keys) keep their raw text: pass 1
neither decodes their tokens nor converts their `{{{ … }}}` literals, so the
caller's event-time evaluation sees each escape as authored.
Excluding a key defers its rendering, not its verdict: the composition
verdict drops an excluded key's schema problems only for a caller that
judges them when it runs the events (Claudine's `post_shell_validate`).
Under `with_selected_host` (`md compose` of a foreign document) nothing runs
the host's events, so `run_with_registry` keeps those problems, setting aside
only what `schemas::pending_rendering_sets_aside` sets aside for `md schema
validate`. A new `with_exclude_keys` caller must say which side it is on.

**Schema pending.** Pending is decided by what a later stage resolves, never
by text shape alone (`PendingDeferral` in `compose/schema_validation.rs`).
Data is final except a key pass 1 resolved provisionally from an unexpanded
command, and template checks read only the `DataPaths::authored_view`. The
caller-owned post-shell pass keeps the older text test
(`value_pending_composition`). The shared lexical test,
`literal_token::holds_pending_syntax`, never treats a whole valid token as
pending. Outside compose, `EffectiveSchema::validate_with_options` validates
the token-decoded instance, while it computes pending on the raw one.

See `darkmatter/docs/inline/interpolation.md#inserted-text-is-data`.

## ComposeReport

```rust
pub struct ComposeReport {
    pub replacements_applied: usize,
    pub interpolations_applied: usize,
    pub toc_links_generated: usize,
    pub shell_expansions_applied: usize,
    pub shell_approvals_used: usize,
    pub page_blocks_rendered: usize,
    pub page_blocks_skipped: usize,
    pub transclusions_applied: usize,
    pub transclusions_skipped: usize,
    pub link_resolves_applied: usize,
    pub link_normalizations_applied: usize,
    pub max_transclusion_depth: usize,
    pub cleanup_changed: bool,
    pub normalization_report: Option<NormalizationReport>,
    pub warnings: Vec<ComposeWarning>,
}

// Check for changes
if report.has_changes() {
    println!("{}", report.summary());
}
```

## Pre-Flight Shell Approval

Shell approval and shell execution are separate concerns:

- **Approval is condition-blind.** `Markdown::compose_preflight(&options)`
  returns a `ComposePreflightReport`; its `approval_set()` is every command that
  *could* run under any state — both `$(...)` ternary branches, `when=`-false
  `::block` regions, and false-condition transclusions all contribute. Collection
  never evaluates conditions, never runs transclusion's merge, and never executes
  anything.
- Nullable whole-value directive targets are evaluated during the recursive
  approval walk. An absent target contributes no child edge, but concrete
  siblings in any branch remain discoverable because the walk does not
  evaluate page-block conditions. A guarded local `NoMatch` is skipped too
  (see "Discovery tolerates a guarded target that has no value yet"); an unguarded
  miss keeps its failure. A permitted remote Markdown child is requested even
  under `when="false"`; remote `::code` is never fetched by discovery, and a
  discovery fetch failure is left for composition to report when reached.
  Public contract: `darkmatter/docs/inline/preflight-checks.md#guarded-inclusions`.
- **Execution is condition-aware.** The inline shell stages run only the
  commands whose branch is reached, gated by
  `ComposeOptions::with_pre_approved_commands(set)`. The invariant
  `execution_set ⊆ approval_set` makes the gate a pure membership check,
  except for a refreshed site (its arguments read a file after an earlier
  command ran), which an exact `shell-commands` rule may also admit
  (`site::prepare_refreshed_site`).
- A body/`::shell-block` command embedding a frontmatter value still pending
  frontmatter-shell expansion is rejected up front as
  `ShellExpansionError::DynamicCommandShape` (never a late `NotPreApproved`).
- A transclusion target depending on a pending frontmatter-shell value is
  rejected by the same fail-closed dynamic-shape boundary before any nullable
  rewrite or child discovery.
- Nested `as_markdown` content is walked like a child, never composed:
  discovery sets `NestedComposeSlot::Discover`, which records each evaluated
  argument and returns `""`, and every string-literal argument in the authored
  source (including untaken branches) is walked too, against the root source.
- Discovery answers shell probes `false`, composes no nested content, and
  answers `ping`/`ping_under` `null`, so a shape that depends on them is
  rejected up front as `ShellExpansionError::UnevaluatedDependencyShape`: a
  `::shell` line, shell-block body, transclusion target, or frontmatter
  `$(...)` value calling `has_alias`, `has_builtin_function`,
  `has_user_function`, `can_execute`, `as_markdown`, `ping`, or `ping_under`,
  and a non-literal `as_markdown` argument that reads one of them or a pending
  frontmatter-shell value.
- ICMP is the second approvable effect. `ComposePreflightReport::icmp_probes`
  carries typed `PlannedIcmpProbe` records (function, target, timeout,
  attempts, and whether a grant already permits it) rather than command
  strings; discovery installs `IcmpAuthority::discovering()`, which records the
  plan and sends nothing. Every all-literal call in the authored source is
  recorded too, so untaken branches contribute. `md compose --shell` prints
  them.
- Only an authored whole-value `$( … )` is a candidate. A `$( … )` an
  expression produced, shell output, a data override, or a decoded literal
  token is data and is never collected. The pre-approval gate collects from a
  snapshot of the document taken before frontmatter pass 1 for the same reason.
- Frontmatter interpolation runs before the root's pre-approved gate, so the
  first nested call there runs the gate against the root document first.
- Schema slot reads are the third approvable kind and are asked **before**
  shell commands: `compose_preflight_approvals*` collects the document
  schema's known slot targets passively (`schemas/slots/grants/targets.rs`)
  and asks `ShellApprovalHandler::approve_slot_reads`; the run-only answers
  (`ComposePreflightApprovals::slot_grants`) reach composition through one
  `SlotSession` (`ComposeOptions::with_slot_session`). With no shell
  operation enabled, `Markdown::compose_slot_approvals` asks alone. A
  pre-flight or reference-check pass uses pinned schemas only and defers a
  template (`schema_validation::defers_template`). Details:
  [schema.md](schema.md), "Schema templates".

### Shell permissions: the captured policy plus the run's approvals

There is no shell policy file and no policy root. Every decision reads the
request's captured `permissions.shell-commands`
(`request.config_snapshot().policy()?.shell()`, a `ShellPermissions`: user ∨
(HEAD ∧ worktree) per segment, `exclusions()` from every layer) plus the
runtime's own state, through `ShellExpansionRuntime::snapshot(request)` (a
`ShellRuntimeSnapshot` of `allow_once`, the run's `saved` rules, and the
`Arc<PermissionPolicy>`; `allows(..)`, `exclusion(..)`, `save_target()`). An
invalid block is `ShellExpansionError::Config` before anything is asked.
Order everywhere (body, blocks, frontmatter, templates, preflight, lifecycle):
built-in blacklist (`check_filled_chain`, `check_template_blacklist`, no
rule set) refuses first, before pre-approvals or the handler; an exclusion
match (`blocks_filled` on the whole chain; `check_template_exclusion` for a
shape) disables every allow, so only `allow_once`/the handler/pre-approvals
admit it; otherwise each segment needs `allows(check_whitelist ..)` or an
`allow_once` key. A filled template whose shape only a rule approved needs
its own approval when an exclusion matches the filled values
(`filled_template_needs_approval`; the lifecycle executor reads exclusions
through `LifecycleHost::shell_exclusions`). Pre-approved membership is not
re-judged against exclusions: preflight already did.

"Always allow" (`AllowExactPersist`/`AllowCommandPersist`/`AllowTemplatePersist`)
calls `ShellExpansionRuntime::save_rule` (or `SitePolicy::save` in
preflight): `config::permissions::persist::save_user_approval`, the rule added
to the run's `saved` set, and the approved keys recorded in `allow_once` so an
excluded command keeps its run approval. A `NotSaved` becomes a
`system/file/not-writable` `ComposeWarning` (`take_recent_warnings`, drained by the
three stages beside `take_recent_approval_count`; preflight returns them in
`ComposePreflightApprovals::warnings`, which the CLI holds in
`PendingTriggerWarnings`). The captured snapshot never changes mid-run.
Each directive takes its own snapshot, so a rule saved earlier in the stage
answers a later directive without a prompt. `ApprovalKey` is mode + bytes or
shape only. The compose fingerprint encodes the rules (`shell_permissions`).

Orchestrators (Claudine) call `compose_preflight`, merge in their own harness
commands, authorize the union once, and pass the merged set back via
`with_pre_approved_commands`. `md compose --shell` reports the condition-blind
candidates. The lower-level `collect_shell_commands(&md, &options)` returns the
raw `ShellCommandEntry` list. See
`docs/inline/preflight-checks.md`.

### Typed shell templates (`shell_expansion/template/`)

The shared model for template-mode approval. `parse_authored` parses
*authored* command text (holes found with `ExpressionFinder::scan_plain` before
quotes, spaces, or operators are read) into a `CommandTemplate`; never
interpolate and then tokenize. `project_types` types each hole from the owning
document's `EffectiveSchema.simplified`, and only a bare top-level property
(`dir`, `fm.dir`) reads a declaration. Each `HoleType` keeps the approval type
(`BroadString` or `StringLike`) separate from its validator, so a numeric
declaration is approved as `{{ string }}` but still validated as a number.
`TemplateShape` is what a `template` rule stores and matches, and
`canonical_text`/`parse_rule` round-trip it. Covers is `rule_covers`, which
gates `schemas::is_subtype` behind `is_string_like`, because `is_subtype`
accepts any identical pair. Exclusion matching errs toward matching: holes
ignore type, redirects are ignored, a one-segment rule matches any chain
segment, and `blocks_filled` treats holes as `*` against filled argv.

The runtime template rejection chain never stores a rejected value; this does
not cover the earlier document-schema verdict, which can display it. Template
authorization and command-result caching remain separate: fill, validate,
check the built-in blacklist and exclusions, and resolve direct targets before result reuse. The native
redirection regressions preserve original stream destinations, so `2>&1 >
/dev/null` retains stderr on original stdout whereas `> /dev/null 2>&1`
discards both. Do not replace a surviving `ToStdout`/`ToStderr` with that
stream's own capture channel.
`check_user_blacklist` (the exclusion matcher, despite its name) already
applies `template` rules to resolved-byte commands. `store::parse_rule_entry`
is the one strict single-rule parser (the configuration loader's); an empty
payload or unknown form is an error, never skipped.

Discovery (`preflight/collect.rs`) also reads each command site as authored
(`parser::authored_directive_commands` + `authored_template`, which drops
directive options; shell-block lines; `authored_shell_template` for
frontmatter `$( … )`) and reports one `ShellCandidate` per site in
`ComposePreflightReport::candidates`, never merged by bytes. Each candidate keeps
`authored_command` independently of template parse success; `program_words_fixed`
and `offered()` retain program-hole restrictions for byte-only host commands.
A site is matched
to its resolved bytes by document order (`resolved`); a count mismatch leaves
it unlinked rather than guessed. `CandidateScope::build` requires the site's
`TypeScope` (its `DeclaredTypes` carry the owner's schema, assembled lazily
only for a site with holes, and the host roots), types holes through
`project_types(&TypeScope)`, marks a hole
`HoleTiming::Deferred` when it reads a root from
`ComposeOptions::with_deferred_shell_roots` directly or through a derived
frontmatter key (`derived_deferred_keys`, inherited by children), and raises
`ShellExpansionError::MissingValue` for an approval-time hole that evaluates
to `null` unless `ScopedType::guard_presence` proves that expression at the
site: then the hole is `HoleTiming::Guarded { guard, roots }` (also for a late
hole a guard proves) and the site `TemplateRequired`. Body sites are typed
on the true side of their enclosing `::block when=` guards,
`page_blocks::BodyGuards::scan(authored body)` + `enclosing_line`/`enclosing`
(by authored body line or byte offset) + `guards::within`: discovery
(`DiscoverySiteContext::build`) and the compose pass (`SiteScope::site`, from
`inline/shell_expansion.rs` and `BlockTemplates::guards`) must pass the same
guards or the shape will not match its approval. Frontmatter `$( … )` sites
pass `&[]` (never guarded). A deferred site is `ModeRequirement::TemplateRequired`, contributes
no entry, and is `TemplateGrammar` if its text is not a template. A host that
places commands late (Claudine's later sequence tasks) adds
`DeferredShellRoots::with_placeholders_template_required()`: every site with a
placeholder is then `TemplateRequired` too. `DeferredShellRoots::late_roots_of`
is the one root-read check (a late root matches only a bare read; `fm.<root>`
is the document's property; a derived key matches either way), and
`derived_deferred_keys`, `value_read_roots` (the keys one value reads, which
`derived_deferred_keys` follows), and `compose::authored_shell_template` are
public so a host building its own candidates (Claudine's sequence `shell:`
tasks and stack `set` values) shares them; Claudine scans a preparation's seed
once and each step's overlay alone.
`MissingValue`/`TemplateGrammar` are `shell_input_violation()`s, fatal through
transclusion notices and nested `||`. `ComposeOptions.pre_approved_commands`
is `ShellPreApprovals` (exact bytes + shapes; a `HashSet<String>` converts to
exact only); `validate_pre_approved` admits a site by bytes or shape.
The runtime allow-once set and Claudine's session cache key on `ApprovalKey`
(mode only). `compose_preflight_approvals` decides per site (built-in
refusal, then an exclusion check over the authored shape and resolved chain,
then exact rule, template rule, prefix rule, then the handler with
`ShellApprovalRequest::offered`/`template`/`exclusion`/`save_target`) and
saves every "always" choice to the user configuration.
The `md` prompt (`cli/src/approval.rs`, also Claudine's installed handler)
numbers only the offered choices (exact, shape, prefix, once, deny for this
run; there is no permanent deny), names an exclusion as `Excluded:`, shows `template.display` as `Command:` with the resolved bytes as
`Resolved:` only when exact is offered, re-asks on an unlisted number, and
denies at end of input; `approve_with_io` is its scripted-I/O test seam
(`cli/tests/l1/approval_prompt.rs`).
A site whose interpolated text no longer parses (a value holding `;`, quotes,
`&&`) is not an error when its authored text is a template: discovery marks
it `TemplateRequired` (`parser::scan_directive_lines` keeps each line's parse
result; blocks and frontmatter fall back to their authored commands, the
latter as `FrontmatterShellAst::Unparsed`).

**Execution (`shell_expansion/site.rs`).** Each stage builds a `TemplateSite`
for a command whose *authored* text has a placeholder: body `::shell` lines
recover it through `BodyProvenance::authored` (an identity `BodyOrigin` over
the pristine body, advanced with every edit), `::shell-block` through
`BlockTemplates`, frontmatter through `FrontmatterProvenance::authored_source`.
`SiteScope::site` types it against `PreparedSchemas::effective_for(..).simplified`
(threaded into the inline stages) and evaluates holes with `LookupEvaluator`
over the stage's state (`ResolvingLookup` for the body, `FrontmatterSeedState`
for frontmatter). `prepare_site` picks the mode: pre-approved → exact bytes
member, else shape member, else `NotPreApproved`; policy → built-in blacklist,
exclusions, exact rule/cached exact key, template rule/cached shape key, prefix (bytes) or
prefix-per-program (template-only), then the handler. `prepare_resolved` (the
old `prepare_directive` body) offers the shape beside the bytes and handles
`AllowTemplatePersist`. `TemplateSite::prepare_template` fills, runs
`check_filled_chain` and `filled_template_needs_approval`, resolves each program with `resolve_direct_target`, and
returns `ExecutionMode::Template` with authored `raw_command`; its cache key is
`template_command_key` (length-prefixed argv), never the rendered line.
Resolved-byte preparation runs `check_filled_chain` (pre-approved path
included) and judges exclusions with `blocks_filled` on the whole chain, so
chain `template` exclusions reach bytes.

**Shared API for hosts (`template/fill.rs`, `template/target.rs`).**
`HoleEvaluator` (closures and `LookupEvaluator<L: EvaluationLookup>`),
`fill_template(&CommandTemplate, &dyn HoleEvaluator, Option<&SiteValues>) ->
Result<FilledChain, HoleError>` (evaluate once per distinct expression →
null/container/NUL refusal → `HoleValidator::accepts` on the original value →
`HoleType::refinement` (the guard-narrowed type, `RejectReason::GuardRefinement`)
→ `scalar_string` → concatenate;
`HoleError::into_shell_error` maps to `MissingValue`/`TemplateValueRejected`/
`ExpressionEvaluation`), `resolve_late_values(sites, eval) -> LateValues`
(only `HoleTiming::Deferred` holes, keyed by host site id + hole index; never
`Guarded`; it checks the declaration and records the refinement verdict for
`fill_template` to enforce),
`resolve_direct_target(program, path, cwd)` (Windows `.exe`/`.com` only; Unix
ELF/Mach-O/fat or `#!`). `TemplateValueRejected` and `TemplateTarget` are
`shell_input_violation()`s like `MissingValue`. The native argv recorder for
tests is `test_toolkit::argv_recorder` (bins `darkmatter-argv-recorder`,
`claudine-argv-recorder`, both behind `test-fixtures`).

### Frontmatter-surface projection

`ComposeOptions::only_frontmatter_surface()` narrows a compose to frontmatter
interpolation and frontmatter `$(...)` expansion (intersected with what is
already enabled). The body comes back exactly as authored: no transclusion is
dereferenced, no body directive or `::block when` is evaluated. With a
pre-approved set, its up-front check uses
`collect_frontmatter_shell_commands(&md, &options)` (frontmatter commands only,
excluded keys contribute none) instead of the graph walk, so a missing include
cannot fail it. Use it to read the frontmatter that drives a step (e.g. a
lifecycle `initialize`) that creates files the body includes; never use the
projected body as a prompt. Full compose and `compose_preflight` still fail on
the missing include.

## Shell Command Caching

Identical commands execute **once per compose run** by default. The cache stores
the whole `ShellOutcome` (status, stdout, stderr, whether a deadline hit), keyed
on the normalized command plus working directory, `strip_ansi`, effective
timeout, and timeout policy (`shell_expansion::cache_key`). Each entry is a
once-cell, so concurrent identical requests share one execution; a failure that
leaves no outcome (missing executable, spawn error) is not cached. Every reader
maps the one outcome: a text reader (`outcome_to_execution`) fails on a non-zero
status, a result suffix (`::ok`/`::exit-code`/`::result`) turns it into a typed
value. The cache is shared across recursive transclusion (it lives in the shared
`ShellExpansionRuntime`, not in `cache::RunLocalCache`). Opt out per directive to
get a full cache bypass (fresh execution at each occurrence) using each family's
own spelling:

- Body `::shell --no-cache <cmd>`
- Frontmatter `$(<cmd>)::no-cache` (combines with the other suffixes in any order)
- `::shell-block no_cache=true` (the flag form `--no-cache` stays a parse error)

Frontmatter suffixes have one grammar, `parse_frontmatter_shell_suffixes`
(`frontmatter_shell_expansion/suffix.rs`), used by execution, the leak guard,
and DMLS: at most one result suffix, no suffix twice, no trailing text. A
suffix is never part of the approved bytes. `ResolvedShellValue` and
`execute_resolved_shell_values` (`frontmatter_shell_expansion/assignment.rs`)
serve a `$( … )` that runs outside a compose (Claudine's lifecycle `set`): bytes
are fixed at `resolve`, and every execution gets a fresh cache. `resolve` takes
its state as a closure, called only for a ternary's branches, so a plain
command never materializes the document. A value given
`with_template` runs as its typed template instead (`prepare_template_value` →
`site::prepare_site`, pre-approved by shape; `with_late_values` fills barrier
values; `execute_shell_values_with` takes the host's `HoleEvaluator`), and
`template_only` keeps one whose interpolated text no longer parses. Discovery
(`preflight/collect.rs::DiscoverySiteContext::awaits_execution`) leaves a body
site reading an `ExecutionDependent` host global to the preparation that binds
it, and skips its presence check. See `docs/inline/fm-shell-expansion.md`.

A repeated command whose executable is on the built-in volatile allowlist
(`uuidgen`, `date`, `openssl`) emits a one-time discoverability warning
suggesting `--no-cache`. See
`docs/inline/shell-expansion.md`.

This shell `no-cache` is unrelated to the HTTP `Cache-Control: no-cache`
directive the remote transport cache honors (always revalidate before reuse).
Keep the two visibly distinct in docs and diagnostics.

## Error Handling

An expression that cannot be parsed or evaluated fails composition whatever
`fail_fast` says: body, frontmatter whole-value and mixed text, directive
targets, `when=`, and `$()` ternaries. The error is a typed
`MarkdownError::Interpolation` anchored to the file, and nothing is emitted.
When the failing `{{ … }}` is provably authored, its source is
`SourceRef::OnDiskSpan` carrying an `AuthoredSpan` (byte range of the whole
construct in the loaded text, plus one-based line and character column);
otherwise it is file-only `SourceRef::OnDisk`, never a guess.

- **Body.** The stages that rewrite the body before interpolation — text
  replacement, page blocks, and directive targets — report the `TextEdit`s
  they applied, and `body_origin::BodyOrigin` composes them into a map from
  the current body back to the loaded text (CRLF-aware). A span projects only
  when every byte was copied from the file. The map is keyed to the exact
  text it describes, so a body rewritten by an untracked path stops
  projecting instead of projecting wrongly. A new stage that rewrites the body
  before interpolation must report its edits through `body_origin::advance`.
  It also records the construct each written run came from
  (`BodyOrigin::producer_of`), resolved through the map before the edit, so an
  edit inside produced text keeps the original producer. Never infer a producer
  from the gap between neighboring segments: adjacent replacements and
  replacements at a body edge have no unique gap.
- **References.** `reference/graph.rs` reads the map from
  `ComposeReport::body_origin` and fills `ReferenceOrigin::authored`,
  `ReferenceOrigin::section`, and `ReferenceInsertion::authored_directive_line`
  (`AuthoredLocator`). `origin.line`, `origin.span`, and `directive_line` stay in
  prepared space because the file-tree model matches in that frame. Only a
  document with a `File` source and loaded text is located; an in-memory or
  remote one has `authored: None` and still has a section.
- **`when=` on a transclusion.** `TransclusionError::ConditionEval` carries the
  loaded file as `ctx`, the authored `line`, and the opener as `authored`
  (`site_scope::authored_opener`); without a proven opener `ctx` is the current
  body and `authored` is `None`, which reports no diagnostic `source`.
- **Directive parse and resolution failures.** A parser or resolver counts
  lines in the body it reads (prepared, or the raw body for the local
  query), so every reader places its failure with
  `site_scope::DirectiveSite` (`of_line` from a parser's line, `of_span` from
  a directive's span) before returning it:
  `TransclusionError::at_authored_directive`, `TocLinkingError`/`FileLinksError`
  `at_authored_line`/`at_site`, and `ShellExpansionError::at_authored_directive`/
  `at_site` (shell carries the proof in its origin: a placed body or block
  origin becomes `ShellCommandOrigin::Authored { site, at }`, which
  `report_diagnostics::shell_source` publishes; `ShellBlockError::at_authored_lines`
  places a block command's lines, excerpt, and inner origin, and a block
  `Parse`/`Unterminated` failure's line and `authored`; every shell-block
  failure leaves the stage counted past the header, so a body-relative parser
  error goes through `shell_blocks::split_block_commands` or
  `ShellBlockError::shifted`), and `PageBlockError::at_authored_lines` (the
  page-block scan in `inline/page_blocks.rs` and `inline/collection_blocks.rs`;
  `ParseDirective`/`UnmatchedEnd`/`UnterminatedBlock` carry `authored`). A
  pairing note's line (`BlockPairError::note_with`) is moved by rescanning
  (`site_scope::scan_note`, `CollectionError::with_file_note`) through
  `DirectiveSite::file_line`, and dropped when unproven. A file document gets the authored line and opener
  (`authored`, which the projection publishes as `source.line`/`column`) or,
  unproven, line `0` (no line in the message, file-only source); a document
  with no file keeps its body line. Sites: `pipeline/phases.rs` (parse, and
  the resolve closure for this document's own TOC/file-links items),
  `transclusion/engine.rs` (tolerated file-links warnings, via
  `TransclusionEngine::with_origin`), `reference/graph.rs`,
  `reference/mod.rs` (`BodyOrigin::capture` of the raw body),
  `preflight/collect.rs`, and `inline/shell_expansion.rs` (parse, site,
  prepare, and execute failures), and the shell-block stage's `map_err` in
  `pipeline/phases.rs`. Pre-flight discovery moves only a command's line
  (`Body`/`ShellBlock`, never `Authored`): its error contexts are the root's,
  so a placed child origin would publish the child's line against the root.
  Nothing compares origins (membership is by normalized command), so placing
  changes no approval. A malformed block found by discovery is the stage's own
  typed `ShellBlockError`, placed like the stage's (its `source_file` is the
  walked document's, so its line is published), and a remote child discovery
  cannot fetch is `TransclusionError::RemoteFetchFailed`; never wrap either in
  `MarkdownError::Transform`. A new reader that parses directives places its failure
  the same way.
- **Inclusion target failures.** A directive that parses but whose target
  fails (an invalid `@`, no match, an unreadable file, a refused fetch, an
  unsupported type) is wrapped in `TransclusionError::Located { site, source }`
  with a public `InclusionSite` (file + optional `AuthoredSpan`), built where
  the inclusion is known: `InclusionSite::of_directive` over the same
  `DirectiveSite::of_span`, or `InclusionSite::of_frontmatter_value` (key,
  list index, value; `transclusion::frontmatter_value_range`, which
  `AuthoredLocator::frontmatter_location` shares). `at_inclusion` never
  replaces an existing site, so a nested child's survives its parents. Sites:
  `transclusion/engine.rs` (block and frontmatter prepare, the `inclusion`
  field of `PreparedTransclusion::{Markdown, Code, RemoteFile, RemoteCode}`
  for load, read, and fetch failures via `target_failure_at`/`fetched_body`),
  `preflight/collect.rs` (resolve, child load, remote fetch), and the graph
  readers, where `reference::at_inclusion` turns a `ReferenceError::{FileReference, Io}`
  into `ReferenceError::Compose(Transclusion(Located))` (`graph.rs` resolve and
  `load_inclusion(…, site)`, `mod.rs` local query, `validate.rs::inclusion_site`
  for `Transclusion` records only). Matchers read the cause with
  `without_site()` (`transclusion_failure_is_fatal`, `skips_unresolved` runs
  before wrapping, `report_diagnostics::transclusion_code`, Claudine's
  `is_missing_include`); the projection publishes the site as `source` and a
  `failure` in `reference_details`, and `tolerated_failure_warning` puts it,
  and a registered code, on a tolerated child's warning, and on the warning
  of an inclusion the engine removes because it did not resolve
  (`engine.rs::skipped_transclusion_warning`: the body and frontmatter
  `skips_unresolved` arms and both remote-disabled `ignore_invalid` arms
  place the error at the directive's or value's `InclusionSite` first; never
  build that warning from the message or `directive.line`). Its status block
  leads the cause's own block with `File:`/`Line:` rows
  (`StatusBlock::prepend_body_line`, `site_scope::line_row`). A link or
  image target whose `FileReference` fails (`[x](@)`) is never a
  `ReferenceError`: `validate.rs::invalid_local_target` makes it an error
  `InvalidReference` issue (`UnreadableTarget` for an I/O class) with the
  class in `ReferenceIssue::failure`, so every validator reports it at the
  record's authored origin.
- **Frontmatter.** `interpolate_frontmatter_located` records the failing
  string's key/index path and the construct's span in it; the pipeline walks
  the crate-private `locate_frontmatter_value` (the schema locator's tolerant
  grammar, which also follows tags; schema documents keep the strict v1
  grammar, which shares indentless sequences, block scalars, and plain and
  quoted continuations) to the authoring scalar and projects through its
  quoting, escapes, line folding, and indentation with
  `yaml_scalar::decode_scalar_node`, which follows libyaml's rules for plain,
  quoted, literal `|`, and folded `>` scalars on one line or several
  (chomping, indentation indicators, CRLF). A tag (`!!str`) or anchor
  (`&name`) before the scalar is skipped and stays outside the span; the
  locator looks past tags only for frontmatter, never for schema documents.
  An alias (`*name`) projects into the scalar defining its anchor, the one
  place the expression is authored, but only when `&name` occurs exactly once
  before it: for a redefined anchor, or the name repeated in a comment or
  string, the span is the alias token itself (`yaml_scalar::alias_token`),
  where the value is certainly referenced, rather than a guessed definition.
  Only an alias gets that fallback. The parser
  reads the YAML lines joined without the last terminator, so the projection
  decodes the same extent. The scalar must decode to exactly the scanned
  string, which is also what rejects a tag that changes the value (`!!int`);
  a value changed after loading (coercion, shell expansion) stays file-only.
  DMLS projects Expression-typed values through the same decoder, but reads
  an alias's definition from its own YAML tree
  (`yaml_scalar::decode_alias_definition`) instead of searching: the search
  is affordable here only because a frontmatter failure ends the run.
- **Replacement output**: an expression an authored `replace:` value
  introduced has no authored span, so it reports file-only.

The helper takes an explicit
`ExpressionFailurePolicy`; only preflight's best-effort frontmatter pass and
the discovery compose pass
(`ComposeOptions::defer_expression_failures`, crate-private) use `Lenient`.
Discovery must stay lenient because it runs without page blocks and would
otherwise reject a failure inside a region a false `::block` removes.

With `fail_fast: false` (default):
- TOC-linking and non-structural transclusion failures are downgraded to warnings
- Structural transclusion errors (cycles, max depth) still return immediately
- Warnings recorded in report

With `fail_fast: true`:
- TOC-linking and other non-structural transclusion failures return immediately
- Structural transclusion errors still return immediately

## Transclusion

The transclusion phase runs after Inline Pre when a source file path is provided. It resolves file-based includes.

### Block Directives

```markdown
<!-- Include another markdown file (recursive) -->
::file ./chapter.md

<!-- Include as fenced code block -->
::code ./main.rs

<!-- Discover document files and render as linked tree -->
::file-links "docs/**/*.md"
::file-links --dir reports --depth 1

<!-- Conditional include -->
::file ./appendix.md when="include_appendix"
```

### Frontmatter Directives

```yaml
---
prologue: ./header.md
epilogue: ./footer.md
---
```

- `prologue` content is prepended before the document body
- `epilogue` content is appended after the document body

### Safety Features

- **Cycle detection**: Prevents infinite recursion from ancestry repetition while allowing shared DAG dependencies
- **Max depth limits**: Configurable depth for nested transclusion
- **Heading re-leveling**: Included markdown headings are adjusted to fit the nesting context (H6 overflow handled gracefully)
- **TOC linking source model**: `::toc-linking` reads headings from the referenced file's raw source, not its recursively composed output
- **Directive target chains**: `compose::target_chain` owns the `::toc-linking` fallback grammar (`"a.md | b.md | false"`) and the selection rule (first existing wins; trailing `false` suppresses; else the first alternative's class). Composition (`toc_linking::resolve_target_chain`) and DMLS (`ParsedDirective::target_chain` + `TargetChain::select`) both use it; never resolve a whole chain as one filename

## Module Structure

```
darkmatter/lib/src/
├── effects/              # Side-effect engine (EffectEngine, verbs)
│   ├── mod.rs
│   ├── error.rs
│   └── verbs.rs
└── markdown/compose/
    ├── mod.rs           # Public API facade (compose_with) + re-exports
    ├── util.rs          # Shared non-stage helpers (git-root, path abbrev, target range, fm prep)
    ├── pipeline/        # Driver spine + operation registry
    │   ├── mod.rs       # run_compose_pipeline* driver
    │   ├── phases.rs    # Inline-Pre/Transclusion/Inline-Post/Finalization dispatch
    │   └── operations.rs # ComposeOperation, ComposePhase, descriptor table, default_order
    ├── schema_validation.rs # Always-on schema validation stage
    ├── preflight/       # Approval-set lifecycle (condition-blind)
    │   ├── mod.rs       # ComposePreflightReport + Markdown::compose_preflight
    │   ├── collect.rs   # Condition-blind graph walk → shell + ICMP effects
    │   └── approval.rs  # Deduped normalized approval-set boundary export
    ├── icmp.rs          # IcmpAuthority: ICMP grants, transport, planned probes
    ├── inline/          # Inline stage runners (free fns over &mut Markdown)
    │   ├── replacement.rs    # run_stage → replacement engine
    │   ├── interpolation.rs  # run_stage → {{ }} body interpolation
    │   ├── page_blocks.rs    # run_stage → conditional ::block regions
    │   ├── shell_expansion.rs # run_stage → condition-aware ::shell execution
    │   └── normalize.rs      # run_stage → heading/structure normalization
    ├── replacement.rs   # Text replacement engine
    ├── link_resolve.rs  # Link resolution (absolute paths)
    ├── link_normalization.rs # Link normalization (portable paths)
    ├── remote.rs        # Remote URL discovery, catalog, RemoteReadConfig
    ├── conditions.rs    # Condition evaluation API
    ├── cache/           # Compose result caching
    │   └── hashing.rs   # Context-aware cache hashing
    ├── context/         # Shared pipeline state + runtime context capture
    │   ├── mod.rs
    │   ├── options.rs   # ComposeOptions, ComposeSource, TransclusionOptions
    │   ├── request.rs   # RequestSnapshot, build_resolution_context, ComposeRequest
    │   ├── runtime.rs   # ComposeContext (the ctx namespace)
    │   ├── report.rs    # ComposeReport, ComposeWarning, SourceRange
    │   ├── effective_state.rs # EffectiveState, builder, merge logic
    │   ├── capture/     # Requirements, ambient/supplied snapshots, and group populators
    │   ├── format.rs    # CSV, markdown list, byte, ordinal formatters
    │   ├── merge.rs     # User ctx + runtime ctx merge policy
    │   └── diagnostics.rs # ContextMergeDiagnostic types
    ├── expression/       # Expression language (shared by interpolation & conditions)
    │   ├── mod.rs       # EvaluationLookup trait, evaluate(), fs gate
    │   ├── lexer.rs     # Tokenizer
    │   ├── ast.rs       # AST types
    │   ├── parser.rs    # Expression parser
    │   ├── functions/   # domain-owned registrations and dispatch
    │   ├── catalog.rs   # Descriptor catalog (parity-tested against functions)
    │   ├── ctx.rs       # CtxLookup (ctx.* runtime context)
    │   ├── fm_namespace.rs  # Reserved fm / fm.* namespace resolution
    │   └── resolve_ctx.rs   # ResolutionContext (cwd, base_dir() tree root, magic paths, remote)
    └── interpolation/
        ├── mod.rs       # Module exports
        ├── lexer.rs     # Expression finder
        ├── ast.rs       # AST types
        ├── parser.rs    # Expression parser
        └── evaluator.rs # AST evaluation
```

## Map and filter (`collection_blocks`)

`::map` and `::filter` are two modes of one executor in
`compose/collection_blocks/` (`parser`, `analysis`, `scopes`, `engine`,
`error`, `diagnostics`, `types`). User docs: `docs/inline/{map,filter}.md`,
`docs/iterables.md`.

- **Operation.** `ComposeOperation::CollectionBlocks` (index 16, CLI
  `--disable collection-blocks`) is grouped with `PageBlocks` into one
  structural traversal between replacement and interpolation. A disabled
  wrapper keeps its markers and contributes no bindings.
- **Shared substrate.** Callbacks are `parse_callback[_spanned]` (never `Expr`
  values); locals are immutable `LexicalScope` frames behind `ScopedLookup` in
  `expression/binding.rs`; `local` is a reserved root. Iterable projection is
  `expression/iterable.rs` plus `scope/iterable.rs`. Callback parameter names
  alias one input subject (`ItemFrame`) for guard facts, and a destructured
  field is that subject's member path (`TypedLocal::aliasing_field`), so
  `p.members` and `{members}` share facts; a map body binds its result subject
  afresh.
- **Schedule.** Gate, then source once, in the enclosing scope. Unsorted: visit,
  filter predicate, extra filter, prefix, map, nested preparation per reached
  item. Sorted: visit/select/key in source order, stable sort (descending uses
  a descending comparator, never reversal), then prefix/map/body. Callbacks
  are serial.
- **Retained scopes.** `BodyProvenance` carries scope/iteration/expansion-owner
  ranges and can project one authored range repeatedly; interpolation, target
  rewriting, shell templates, links, and transclusion preparation pick their
  lookup at the authored site. Never recompose produced text.
- **Budgets.** `IterationLimits` (100,000 visits, 16,777,216 bytes, `NonZeroU64`)
  via `ComposeOptions::{with_max_iteration_visits, with_max_expansion_bytes}`,
  read through `iteration_limits()`. One `IterationBudget` is shared through
  `PipelineRuntime::clone_for_child`; `ExpansionWriter` reserves before every
  append; cache entries record `ExpansionUsage` and reuse reserves it again.
  Preflight charges nothing. Exhaustion is request-fatal, including through
  `as_markdown()` fallbacks.
- **Discovery boundary.** Passive `analyze_collection_blocks` runs no handlers
  or I/O. `analyze_collection_blocks_report` returns the same first defect
  with the recovered sources authored before it; the call precheck feeds
  those into its authored-order prefix, so a static rejection keeps them. Preflight (`preflight/collect.rs`)
  enumerates sources condition-blind (a discovery budget: every gate and
  item) and evaluates only the dependency slice for targets; selection,
  sort and prefix are never evaluated. Child edges are keyed by authored site,
  iteration path and explicit-parameter identity; a graph-backed request
  never late-approves a new target. Local-dependent shell holes are
  `Deferred` and `TemplateRequired`. Reference preparation
  (`reference/graph.rs::prepare_content`) is the opposite: it runs the
  ordinary `CollectionBlocks` traversal (gates, selection, sort, prefix,
  on its own root run's budget) so each copy it checks is one composition
  keeps, never with `ShellExpansion`, and `build_node` judges a copy's
  `when=` through `SiteLookup` over the prepared `ScopeRanges`. A
  condition-blind expansion there would check filtered-out items and every
  `::block` gate, and report references composition never produces.
- **Diagnostics.** Public events use collection, directive, and expression classifications,
  including `expression/runaway` for exhaustion. The event preserves authored
  `location` and iteration frames in `trail`. Internal diagnostics keep spans. Engine and precheck sites name the body under a `document`
  placeholder until `inline/collection_blocks.rs::anchor` / `call_precheck.rs::collection_rejection`
  re-anchor them to the loaded file; a file-less document keeps the body site,
  named by its context identity (`Markdown::identified_unfiled`) when it has
  one, so a host can tell its generated body from a remote child's. The same
  holds for `TocLinkingError`/`FileLinksError`: each names its `document`
  (`Markdown::error_document`: the file, else the identity), stamped by the
  compose stage, the transclusion engine, and the pre-flight walk, and
  `reason()` is its line-free message, which a tolerated failure's warning
  uses for a document with an identity (`Markdown::generated_identity`).
  That warning keeps the error's own code
  (`report_diagnostics::directive_failure_code`, at both tolerating sites:
  `pipeline/phases.rs::tolerated_failure_warning` and the engine's
  `ignore_invalid` file-links skip), and each such code is in
  `COMPOSE_DIAGNOSTIC_CODES` so `--deny` takes it; never let a tolerated
  failure fall back to `internal/bug`. `error_diagnostics` also
  classifies a bare `ReferenceError` in a source chain (a
  `FileTreeError::Reference` from `md graph`) as the typed cause classification.
  Block-pair reasons are line-free too; the secondary line (`BlockPairError::note`)
  rides in the consumers' `note` field and their `Display`. Recovery: `with_allow_untyped_{map,filter}_variables`.
  Budget counters stay context-free (`CollectionError::budget`); the stage
  that charged them locates the failure. A later body stage's failure at a
  site inside a copy goes through `site_scope::scope_failure` (or
  `BodyProvenance::scope_failure`), which locates an unlocated budget failure
  and wraps anything else in `MarkdownError::InIteration(IterationFailure)`;
  fatality/recovery checks read `MarkdownError::without_iteration()`, and
  `report_diagnostics` is the one projection (it joins nested paths and
  appends `at <path>`). Never rebuild provenance from a message.
  Shell-block command preparation/execution enters the command's own offset;
  combined-output charging uses the block replacement's start. Keep those
  distinct when changing stage failure boundaries.
- **Order identity.** Cache/graph keys add an order fingerprint
  (`biscuit-hash`) alongside canonical value hashes.
