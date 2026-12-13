---
kind: feature
created: 2026-12-06
status: human-in-the-loop
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
required-rulings:
    - Choose how older tools share the cache after the symbol index ships.
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-12
review-iterations: 0
implemented: false
related:
    - 2026-12-04-blast-radius
    - 2026-12-04-runnable-test-dependents
    - 2026-12-06-blast-radius-search-loops
    - 2026-12-06-cache-eviction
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
open-rulings:
    - "How should older tools share the cache after the symbol index ships? Version the shared layout and coordinate the upgrade (recommended), or keep the verified layout compatible and make the index additive."
---

# A symbol index for Tree Hugger

This design follows the author's December 6, 2026 decisions on symbol
queries and stored references. It specifies what the index must represent,
what makes an answer trustworthy, and how the work can ship in stages.

## Why this exists

Tree Hugger parses and caches one file at a time. A developer's questions
often span many files. Where is `UserEvent` declared? Which types still
need documentation? Which functions call this one? Today, a package
search reads and hashes every eligible source file before it can use the
cache to answer those questions.

The index records which declarations are in a scope and how those
declarations are related. An indexed lookup can then return names, paths
and spans together. Keep sharing file analyses by content across
checkouts. Design for the whole query set and deliver it in stages.

The blast-radius feature in `2026-12-04-blast-radius` uses
`get_public_symbols()` to suggest names in a Markdown editor. Its target is
about 200 ms for a stored suggestion list, once per scope per run. The
editor needs a useful list even when the user has never run `hug`.

## What exists today

The cache is one SQLite database per user by default. An analysis can be
reused when its bytes, language, extraction inputs and requested coverage
match. It holds indexed names for declarations, imports, exports, members
and references. The `package` and `file` tables can map a scope's paths to
analyses, but normal queries do not maintain that inventory.
[Tree Hugger cache design](tree-hugger/docs/cache-design.md)

A name index can find stored content that declares `parse`. It cannot say
which checkout or current path contains that content. The name indexes
also cannot distinguish a use of one `parse` from a use of another. The
`tree-hugger` library's package search proves those bindings on demand
using source and package configuration captured for the request.
[The package reference search](tree-hugger/lib/src/package/references/mod.rs)

The December 6 sample in `2026-12-04-blast-radius` measured about 133 s for
a warm depth-two dependents search across seven packages. Around 70% of
that run went to repeated name lookups and repeated walks of candidate
files, the work addressed in `2026-12-06-blast-radius-search-loops`.
Separately, the cache grew from 235 MB to 427 MB in one afternoon and
held 5,660 analyses, all used within the previous three days. These
figures describe the file cache and the old search. They establish the
baseline for the design.

## The questions the index must answer

| Field or filter | Question | Evidence |
|---|---|---|
| `name` | Which qualified names match this glob? | Declaration names and paths in the requested scope |
| `kinds` | Which declarations are functions, structs, enums or other kinds? | The declaration's existing kind |
| Public interface | Which names can a caller use from the package's public entry points? | Declared visibility, module routes and re-exports the resolver can prove |
| `commented` | Which declarations have an attached comment? | Ordinary comments and documentation attached to the declaration |
| `docblocked` | Which declarations have documentation? | Existing language-specific documentation rules, including Python docstrings |
| `depends_on` | Which declarations use the given declaration? | Direct links whose target is the given declaration |
| `dependants` | Which declarations are used by the given declaration? | Direct links whose source is the given declaration |

The two relationship fields describe the **returned declaration**.
`{ depends_on: ["UserEvent"] }` finds declarations that use `UserEvent`.
`{ dependants: "handle_event" }` finds declarations used by
`handle_event`. A list of names in one field matches any of those names.
Different fields all have to match. If a selector matches several
declarations, search all of those declarations and return each matching
record once. Paths and qualified names let a caller narrow the selector
to a particular declaration, for example `src/events.rs#UserEvent`.
Follow further links only when the caller explicitly requests depth
through an interface that supports it.

Keep the existing declaration kind vocabulary and file-level visibility
rules. For example, a Rust `pub fn` inside a private module still has
declared public visibility. A proven `pub use` from a public entry point
can make it part of the package's interface. Keep the re-exported spelling
as a route to the same declaration. Report a coverage limit when the
public route cannot be established for a requested language or construct.
[Visibility](tree-hugger/docs/symbol-kinds-and-visibility/visibility.md)
[Re-exports](tree-hugger/docs/reexports.md)

`{ kinds: ["struct", "enum"], docblocked: false }` finds known
undocumented declarations. Use the existing documentation metric for
`docblocked`. For `commented`, count documentation or an ordinary leading
comment attached to the declaration, with adjacency following the
language's rules. A comment inside a function body or trailing another
declaration says nothing about the next declaration. Until a language's
comment attachment is supported, its value is unknown. An unknown value
matches neither `true` nor `false`.
[Documentation flags](tree-hugger/docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md)

### Library, CLI and expression functions

Use one Tree Hugger library query for the CLI and Darkmatter callers, with
the same selectors, deterministic ordering and coverage. The schema design
defines the CLI spelling and how coverage appears in its output. Emit one
record per declaration with its name, qualification, kind,
repository-relative path and source span. Sort by repository-relative path
and source position, using the declaration ID to break ties.

- `get_symbols(glob)` and `get_symbols({ name: glob })` return an ordered
  array. The glob matches qualified names. The default scope is the
  document's package, or its package area if there is no enclosing package.
  An explicit repository-relative `path-glob#name-glob` can select across
  areas or from outside an area. The first expression release supports a
  glob and the equivalent `name` field.
- `find_symbol(...)` takes the same input and returns the first record in
  that order. These two functions promise current results. An unchecked
  file could add a match or change which match comes first. Return `null`
  or an empty array only for a verified empty result. If the available
  evidence cannot answer the query, defer the value in a passive request.
  In effectful evaluation, surface an incomplete lookup with a diagnostic
  that distinguishes it from a failed read or a denied input.
  Register the code and its typed coverage details in Darkmatter, expose
  them in language-server completion and validation, and document how a
  lifecycle failure handler can branch on `err.code`. Keep the documented
  return shapes and declare them in Darkmatter's function catalog.
- `get_public_symbols()` returns an array of author-facing selector
  spellings such as `src/events.rs#UserEvent`. It takes no arguments. Use
  the document's package or package area and return an empty list for a
  document outside both. Deduplicate before the initial cap of 5,000.
  Prefer each language's selected kinds first, starting with public Rust
  functions, structs and enums. This list is advisory and may come from a
  previous snapshot. An empty list leaves the author free to type a name.

Apply Darkmatter's captured file-read policy before probing or collecting
inputs and before exposing cached facts. Use the document's source
context. A shared cache or provider must not reveal names, paths or
relationships the requesting document cannot read. Check the inputs that
support the answer, including a route through a re-export. Share the
per-run suggestion result only among requests with the same scope and
read policy. Preserve the source, manifest, listing and missing-path
observations that can change the answer. Keep passive validation, hover
and completion free of source scans and expression execution. Suggestion
slots use the existing slot admission and evaluation path when explicitly
resolved.
[Darkmatter permissions](darkmatter/docs/topics/permissions.md)
[Darkmatter schema resolution](.claude/skills/darkmatter/schema.md)

## Design decisions

### Keep file analyses reusable and scope answers to a checkout

Keep file analyses path-independent. Record a checkout's package
inventory separately, with the eligible file identity and analysis key
for each path. Reuse the current scanner and package boundary rules,
including ignore handling, exclusion of nested packages and independent
checkouts, and deduplication of alternate spellings of one file. A package
area query combines its package inventories and any eligible area sources
outside packages. Two worktrees can reuse a file analysis while reporting
different paths, module routes, and current declarations.

Use the existing Tree Hugger declaration ID, which is based on language,
file identity, kind, qualified name and the declaration's ordinal among
same-named siblings. Adding a comment elsewhere in the file can move a
span while the ID stays the same. A move, rename, kind change or a change
to the order of same-named overloads can change which declaration an ID
identifies. Bind stored links to the source versions used to prove them
and update spans from the same snapshot. Keep historical lookups pinned
to their own base inputs for blast radius and dangling uses.
[Declaration IDs](tree-hugger/docs/symbol-records/fields.md#ids)
[Blast radius scope and evidence](tree-hugger/docs/blast-radius.md)

### Store proven links and refresh only what an edit can affect

Store a direct link once, indexed in both directions. A link carries the
source declaration when known, the target declaration, and enough
evidence to explain the binding, including the reference site and any
import or re-export route. Preserve the existing same-file and cross-file
confidence tiers and coverage reasons. A matching name alone is a lead.
Keep it available as uncertain evidence for consumers that request it,
without turning it into a proven or transitive dependency. Keep ownerless
sites as evidence without inventing a source declaration. Design
endpoints to span packages because the blast-radius feature also needs
to follow references into dependent packages. Deliver cross-package links
only for routes the resolver can prove.

Refresh links from the edited file alone when the resolver can establish
that inputs visible outside that file are unchanged. The existing
name-index digests check the integrity of those indexes. A reuse decision
needs the full binding inputs for the supported relation. Include
declaration and member signatures, types, imports that contribute to
binding, re-exports, visibility and module routes as applicable. Changes
to file membership, module paths, resolver revisions or relevant
configuration invalidate the affected scope even when no source bytes
changed. For example, changing the Rust edition in `Cargo.toml` can change
which traits are in scope. In the `tree-hugger` library, reuse
[`canonical_digest`](tree-hugger/lib/src/cache/mod.rs) for these
fingerprints. It uses `biscuit-hash` and encodes field boundaries so
different sets of inputs cannot produce the same input bytes by accident.
Where a binding spans packages, its validity also depends on the
inventories and routing inputs used in the other packages.
[Cache name indexes](tree-hugger/docs/cache-design/entry-format.md#name-indexes)
[Blast radius and package configuration](tree-hugger/docs/blast-radius.md)

When those inputs change or equivalence is unknown, invalidate the
affected links and refresh the scope in the background. Reuse stored links
only for relations whose inputs can justify that reuse. Resolve other
relations from the captured sources when requested, carrying the same
limits as the existing resolver. For example, Tree Hugger can report that
an unexpanded macro limits coverage without making claims about the
declarations or calls inside its expansion.

> **Reader's note.** The original draft treated identical lists of
> declarations, exports and members as proof that other files' bindings
> would stay put. A module or manifest edit can change bindings while
> those lists stay identical. Checking the inputs each resolver actually
> reads preserves the fast path for supported edits and keeps incorrect
> links out of current reports.

### Publish coherent snapshots and report what the query could check

A refresh captures the eligible paths, source versions and resolver
inputs together for the scope. Publish its mappings, declaration rows and
completion information atomically. Links carry the snapshot they were
resolved against. Readers can use new declarations while links are
being rebuilt, with relationship coverage marked accordingly. Readers
must never combine links with a different version of either endpoint or
interpret an unfinished scope as an empty one. Use guarded publication so
overlapping workers cannot publish an older capture over a newer one.
A failed or interrupted refresh leaves previously published data
readable for advisory use or the next refresh.

```mermaid
flowchart LR
    A[Capture changed scope] --> B[Publish declarations]
    B --> C[Editor can offer updated names]
    B --> D[Resolve invalidated links]
    D --> E[Publish links for the captured scope]
    E --> F[Verified reports can reuse the links]
```

A library result reports freshness, how the answer was obtained, and
coverage for the requested scope and facts. These describe independent
properties. A query resolved on demand can be current and still miss
calls hidden inside an unexpanded macro. Use typed reasons for missing
inventory, invalidated inputs, unreadable files and unsupported facts.
Record an actual empty scope only after inventory and requested coverage
have been established.

- **Editor suggestions.** Return permitted stored names immediately, or
  an empty advisory list when no permitted snapshot is available. Queue
  work through the editor's background worker for the nearest requested
  scope, and make refreshed suggestions available after publication.
  Coalesce overlapping refreshes that can use the same admitted inputs.
  Start a new suggestion lookup when the editor observes a new snapshot
  after the request finishes. A missing, locked or damaged cache must
  leave the editor responsive.
- **Queries for current evidence.** Reuse the index when the request can
  verify the relevant source versions, scope inventory and configuration.
  A foreground report can capture and resolve the current inputs when it
  lacks that proof, sharing the same bytes with the existing resolver.
  If narrowing to files that mention a name, apply the existing
  candidate-selection and coverage rules, including aliases and
  uncertain evidence. If an input is unreadable or proof is otherwise
  unavailable, report the coverage limit. Cache absence, contention or
  damage remains a recoverable miss for existing foreground commands.
- **Refresh providers.** Provide one Tree Hugger library refresh entry
  point for normal foreground commands, the editor and a future
  Rendezvous daemon. First use works through the library and editor with
  the daemon absent. A watcher can schedule refreshes and invalidate
  observed changes. On startup, after a gap in events, or without a
  reliable record of changes, reestablish the inventory before treating
  stored results as current. A stored path or timestamp alone is
  insufficient evidence for a current report.

> **Reader's note.** The no-wait requirement applies to editor
> suggestions. A report used to decide which tests to run needs the
> current sources. When no process has kept the index current, the
> foreground report can do the same work it does today and still give
> the user a reliable answer.

### Keep the cache maintainable

Recording live paths is an intentional extension of the scope of
`2026-12-06-cache-eviction`, which leaves scope inventory dormant. Use
its 30-day idle policy and 2 GB occupied-page cleanup target, counting
the symbol index's tables and their indexes in the budget. Publication
can temporarily go above the target. Scope entries and links are
rebuildable. Give them an eviction unit and last-use accounting so unused
snapshots can be removed and live inventories cannot pin file analyses
indefinitely. Removing bytes that support a snapshot must invalidate or
remove its affected rows together, with shared analyses eligible for
removal once no retained unit protects them. Count a trusted indexed
answer, including a verified empty result, toward last use.

Keep maintenance bounded and off the editor's read path. Preserve
exclusive deletion until a replacement design proves a delayed writer
cannot touch a recreated entry. Keep read-only inspection read-only and
make updated clear and prune account for the index and its dependencies.
If a long-running provider keeps maintenance from acquiring exclusive
access, it must release its cache connections between work units so
maintenance gets a chance to run. The cache layout and mixed-version
rollout need the author decision below.

## Spikes

Use one host and a quick sample from this repository. Record the input,
command, elapsed time or occupied bytes, and distinguish measurements
from estimates. The existing warm search and cache-growth figures already
describe the old costs. The separate editor sample in
`2026-12-04-blast-radius` already measured 26 ms for completion from
5,000 prepared names. Use that result for the cap. It does not measure
the new index lookup or first publication.

1. **Size.** Measure declaration and link rows and occupied database
   pages in a trial index for one package. Use that sample to estimate
   repository-wide size and the added cost of retaining an edited
   snapshot under the 2 GB cleanup target. If the live set is too large,
   keep declarations and use on-demand resolution for relations whose
   stored links make the working set too large.
2. **Upkeep.** In the largest package, sample one file edit whose
   resolver-visible facts stay the same. Compare rebuilding the package's
   links with refreshing the edited file's links to size the possible
   savings and the background rebuild cost. Establish when that fast
   path is correct from the resolver's inputs and focused correctness
   cases. If package rebuilds would delay useful answers, prioritize
   declaration updates and resolve affected links on demand until a
   background rebuild finishes.
3. **Suggestions.** In the largest area, sample the first useful
   suggestion list with an empty cache, then read the stored list.
   Record what the editor can return immediately and when the useful
   list appears. Compare the stored lookup with the roughly 200 ms
   suggestion target. If cold publication dominates, publish the requested
   scope's declarations before building links or other scopes. If stored
   lookup dominates, address the lookup and result preparation in the
   declaration stage.

## Delivery and acceptance

The deliverable of this design is the storage schema, query and refresh
contracts, and staged delivery plan. Choose the rollout, run the short
spikes, and settle the table layout and index lookup paths before
re-evaluating `2026-12-06-cache-eviction`,
`2026-12-06-blast-radius-search-loops`, and
`2026-12-04-runnable-test-dependents`. These specifications were written
for the file-keyed cache. Preserve their report and maintenance contracts,
and have the author decide which planned implementation work is still
needed once the schema is defined. Runnable-test placement still uses the
captured Cargo targets and module routes. A stored dependency link by
itself is insufficient to produce a runnable test selector.

1. Deliver scope inventory and declaration queries first. Connect
   stored public suggestions and first-use refresh to the editor.
   Verify that an uncached foreground report and one using the index
   agree on the same inputs. Exercise an empty cache, identical bytes in
   two worktrees, a rename and deletion, and a newly eligible file.
2. Add proven links and their coverage to queries. Verify forward and
   reverse lookup, duplicate names, movement of a declaration's span,
   an edit confined to a function body, a changed re-export or
   implementation, and a manifest-only change. Check that an
   interrupted refresh, a concurrent stale writer, and an eviction leave
   a coherent answer or a recoverable miss. Keep `hug refs` and
   `hug blast-radius` report parity, confidence and exit behavior.
3. Extend the query fields and languages as their evidence becomes
   available. Keep unsupported evidence visible as a coverage limit.
   Document the CLI and library query, editor refresh behavior, cache
   maintenance and rollout in the Tree Hugger and Darkmatter docs when
   those behaviors ship.

## Open Questions

### How should older tools share the cache after the symbol index ships?

The author called for a database format change to support indexed scope
queries. The eviction fix also promises that old and new tools can use
the same SQLite file. Today, a tool that opens an unknown layout runs
uncached, while an older tool that opens its known layout can clear or
change the existing inventory without knowing about the new index.
The chosen rollout determines what a developer running different builds
of `hug`, `md` and Claudine sees.
[Cache layout verification](tree-hugger/docs/cache-design/entry-format.md#the-database-file)

1. **Recommended: version the shared layout and coordinate the upgrade.**
   For example, an updated `hug` and `md` share a verified layout-2 cache
   with declaration and link tables. An old `hug` that opens it uses its
   existing uncached fallback. The layout can enforce one set of
   publication and deletion rules, and maintenance can account for
   analyses and index rows together. The cost is temporary loss of
   caching for older tools and a possible cold start. Define compatible
   readers, an atomic upgrade or rebuild of a verified legacy cache, and
   a rollback path that restores or recreates the old cache. Leave
   foreign or unrecognized files untouched. Recommend this because
   current answers depend on all writers obeying the same inventory and
   invalidation rules.
2. **Keep the verified layout compatible and make the index additive.**
   For example, old `hug` still reads its file analyses while new
   `hug` can also read link tables with their own version and
   completion state. Older tools keep cache hits during rollout. The
   cost is preserving every legacy write, clear and cleanup path,
   including the dormant inventory if it is reused. New readers need
   reliable invalidation when old writers change or clear base rows,
   and old maintenance must not strand or pin index data beyond the
   cleanup policy. Demonstrate those properties with old and new
   writers before choosing this layout.

## Non-goals

- Delivering every query field or language in the first release.
- Replacing Tree-sitter, expanding macros, or requiring a compiler to
  resolve a reference.
- Providing an index service for consumers outside the repository.