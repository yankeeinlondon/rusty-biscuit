---
kind: feature
created: 2026-12-04
status: human-in-the-loop
area: claudine
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
required-rulings: []
reviewed: true
reviewed-by: "codex/gpt-6.2-sol"
reviewed-on: "2026-12-06"
review-iterations: 0
implemented: false
depends-on:
    - 2026-12-04-runnable-test-dependents
    - 2026-12-06-symbol-index
related:
    - 2026-11-30-log-entries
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
    - "Where should the test slice limit be applied to the built test list?"
    - "How should installed tools consume the CI test-input rules?"
    - "How should the schema offer editor-only symbol suggestions?"
---

# `claudine blast-radius`: what a change can affect

The author rulings record the agreed behavior. Rulings 12 to 14 closed the
last three open questions: where file-read evidence comes from, where the
test limit is counted, and how the editor suggests symbol names. Ruling 15
adds the symbol index those suggestions are served from. The
package-level test report has its own specification.

## Why this exists

Testing is the most expensive part of an implementation run. The final phase
of `2026-11-30-log-entries` took about 13 hours, most of it finding and
fixing tests the change had broken in batches, and it reported Windows as
passing after running only selected tests there.

The implementation prompts now tell an agent to work outward through
brackets (`prompts/_test-scope.md`): the changed symbols within their
package, then the changed packages in full, then the packages that depend on
them, and only then other operating systems. Today the agent works each
bracket out by hand, mostly at the package level, and no tool tells it which
documentation a change has made stale.

One command should answer, quickly, "what can this change affect?"

## What the command returns

`claudine blast-radius` compares the working tree with a Git base and
reports:

1. **The symbols that changed**: added, removed, and modified, and for each
   whether its public interface changed.
2. **Tests in changed packages** reached through source references, plus
   changed or added tests and tests that read a changed file directly.
3. **Tests in dependent packages** reached through the changed public
   interface or through a known changed-file read, with the evidence needed
   to choose a focused run.
4. **Documentation that may need updating**:
    - **primary**: a document whose `blast-radius` frontmatter names a symbol
      that changed;
    - **secondary**: a document under a configured set of folders (in this
      repository, `{package-area}/docs`) that links to or transcludes a
      source file that changed, or that refers to a symbol that changed.

It serves two readers: an agent deciding what to run and what to update, and
a person reviewing a change.

## Where the work lands

Claudine renders the report that Darkmatter exposes to prompt authors.
Each package supplies the facts it already knows how to collect.

| Capability | Owner | Exists today |
|---|---|---|
| Changed declarations against a Git base, classified as signature, body, docs, or formatting | tree-hugger | yes (`hug blast-radius`) |
| Dependents of a changed declaration, with a proof tier and a depth | tree-hugger | within one package only |
| Dependents in other packages | tree-hugger | no |
| Which tests test a symbol, as runnable test names | tree-hugger | no; `2026-12-04-runnable-test-dependents` |
| The package graph and which packages depend on which | sniff | yes |
| Document links, transclusions, and frontmatter | Darkmatter | yes (`md graph`, `md get`) |
| Which tests read a repository file | tree-hugger (ruling 12) | no; the CI planner has its own, coarser reader for CI scope only |
| Combining those facts into one report | Darkmatter library | no |
| Printing the report | Claudine | no |

## Prerequisites

`2026-12-04-runnable-test-dependents` makes `hug blast-radius`
mark runnable tests, follow callers to them, and report each as the package,
target, and path nextest uses. Reuse its source-level evidence, placement,
and coverage limits. It lands after `2026-12-06-blast-radius-search-loops`,
which changes the same search code. Shared automatic cache maintenance comes
from `2026-12-06-cache-eviction`. Use that library path when enabling the
persistent cache in Darkmatter. The test-placement specification records an
earlier language order. Its Rust scope is sufficient here, and the author
uses the December 6 language order below for later test-selection work.
On 2026-12-06 the author held these three specs until the schema design of
`2026-12-06-symbol-index` is complete, and will evaluate each against it
then, so the order and content described here may change.

## Performance

The command runs at the start of each implementation phase. The existing
repository-wide sample below covers 1,459 changed files in seven packages.

tree-hugger's cache today (one SQLite database per user, `~/.tree-hugger.db`):

- stores each file's analysis by **content**, so an unchanged file is never
  parsed twice, in any checkout;
- keeps per-file **name indexes** (declared, imported, exported, member, and
  used names), which `hug blast-radius` uses to decode only the files that
  can mention a changed name;
- stores **nothing across files**: which reference binds to which
  declaration is worked out again on every run, and there is no stored
  symbol-to-test or package-to-package reference graph.

Compute reference paths from the captured sources and name indexes on each
run. The existing measurements identify two costly loops that
`2026-12-06-blast-radius-search-loops` removes. A persistent reference graph
would also have to invalidate bindings when a manifest, re-export, module,
or implementation changes elsewhere in a package. That work was deferred
here; ruling 15 reopens the question and decides it from spikes. The
existing measurements answer the package-search and grammar-size questions.
The cross-package resolver was unavailable during the measurement, so its
cost is still unknown. Any timing of that new work should be a quick sample
on one host.

## Spike findings

Three spikes were run on 2026-12-06 against the working tree. Each figure is
measured unless it says otherwise. The machine had a load average of 10 to
17, so absolute times are pessimistic.

### What tree-hugger costs a binary that links it

Two release binaries were built outside the repository: Darkmatter's library
alone, and the same plus a call to `tree_hugger::blast_radius`.

| | Darkmatter only | With tree-hugger | Added |
|---|---|---|---|
| Stripped size | 52.6 MB | 97.3 MB | 44.7 MB |
| Read-only data (the grammar tables) | 6.8 MB | 36.7 MB | 30 MB |
| Code | 37.4 MB | 49.8 MB | 12.4 MB |

- tree-hugger adds 31 crates to Darkmatter's library and `md`, and 25 to
  `dmls` and Claudine, which already link the same SQLite. They are the 16
  grammar crates, tree-sitter, SQLite, zstd, and postcard.
- The four largest grammars (C#, Zsh, Scala, Swift) are 17 MB of the 30 MB.
  The Core tier of ruling 10 is about 6 MB, which makes the added size
  about 21 MB (estimated from the per-grammar sizes, not built).
- The new crates take about 118 s of compile time in total across 74 units,
  spread over cores: SQLite 33 s, tree-hugger 26 s, zstd 14 s, the grammars
  about 35 s. The wall-clock difference was not isolated.
- Run time is barely affected. `hug`, which carries every grammar, starts
  in 4 ms with 13 MB resident; unused grammar tables are never paged in.
  The costs are link time, cold compile time, and install size.
- `libsqlite3-sys` links a native library, so Cargo allows one version per
  binary. tree-hugger, `dmls`, and Claudine must upgrade `rusqlite`
  together.

### What a repository-wide search costs

Measured against base `ae1fd0fea` (the last commit before the final phase
of `2026-11-30-log-entries`): 1,459 changed files, 799 of them Rust, in
seven packages.

| Run, warm, summed over the seven packages | Time |
|---|---|
| `--depth 2` | about 133 s |
| `--depth 1` | about 70 s |
| `--depth 2`, exported non-test changes only | about 53 s |
| `--count` (no dependents) | about 11 s |

- About 70% of a warm run is two loops whose cost is files multiplied by
  changed symbols: one index query per file and name, and one walk of each
  candidate file per changed symbol. Neither is reference resolution.
  `2026-12-06-blast-radius-search-loops` removes both and holds the stage
  breakdown.
- At this size the name indexes prune almost nothing: 1,044 of 1,133 files
  in `darkmatter/lib` were candidates.
- The cross-package search is small. Only 173 exported declarations changed
  signature or were added or removed. In the packages that depend on the
  changed ones, about 800 files mention any of those names, and six common
  names (`source`, `render`, `facts`, `prepare`, `Node`, `spelling`) supply
  most of them; without those six it is about 300 files. The cache held 84%
  of those packages' files, so these are lower bounds.
- Rust references into another crate are not resolved today (the lookup
  answers "outside"), so the cross-package pass itself could not be timed.
- Estimates, not measurements: with both loops removed, 45 to 55 s warm on
  this change, or 25 to 30 s with candidate files parsed in parallel; with
  stored references, about 10 s when few files changed, and 30 to 90 s once
  after a change this large.
- Stored references would be invalidated per package, not per file: in Rust
  an `impl` anywhere in a crate can change what a name binds to, and a "no
  target" answer holds only while every file of the crate is modeled
  cleanly.
- Every run reads and hashes every file of the package, because the name
  indexes are keyed by content and nothing stored maps a path to its key.
  tree-hugger has `package` and `file` tables for that mapping, but nothing
  writes them.
- The cache is never pruned: 427 MB for 5,660 analyses after three days.
  `2026-12-06-cache-eviction` fixes that.

### What a `suggest` slot can carry, and who evaluates it

Tried with the working tree's release `md` and `dmls`. The installed
binaries were from November and behave differently.

| Names in the list | Background resolution | Completion request |
|---|---|---|
| 500 | 19 ms | 5.5 ms |
| 2,000 | 19 ms | 12 ms |
| 5,000 | 46 ms | 26 ms |
| 20,000 | 449 ms | 419 ms |

- **Size is not a limit.** The 25,000-visit limit counts callback
  iterations, so a list read with `load_data` uses none; the same list
  passed through `map` fails at 26,000. The 4 MiB limit is not charged for
  a file a slot reads. Neither limit is configurable.
- **The slot is evaluated by every command, not only DMLS.** `md compose`,
  `md schema validate`, and `md clean` resolve it, as
  `darkmatter/docs/topics/schemas/schema-slots.md` documents. A missing or
  unapproved names file fails validation with exit 1. Ruling 14 accepts
  that every command evaluates the slot.
- **An empty list is an error.** `try(load_data(...), [])` recovers a
  missing file, but a `suggest` whose only candidate is a slot that
  produced nothing fails with `schema/empty`.
- **A shared schema cannot see the document's area.** In a slot,
  `package_area(".")` and `ctx.current_package_area` give the area of the
  schema file, and `ctx.self` and `fm.*` are refused. Only a slot in the
  document's own inline `$schema` evaluates beside the document.
- **Paths and approval.** An explicit relative path resolves from the
  schema file and an implicit one from the repository root. Inside a
  repository a `.json` file needs no approval.
- **Deduplication is quadratic.** Candidates are deduplicated by linear
  scan, which is why 20,000 names take 0.4 s; a 600,000-name file did not
  finish in 60 s.
- Not tried: Claudine's own code paths, a refresh after the data file
  changes, and whether an editor client copes with a completion payload of
  1 to 5 MB.

## Rulings

Decided by the author on 2026-12-04.

1. **Bracket 1 is the nearest tests, up to the slice cap.** Tests are taken
   in distance order until the 200-test `just test-slice` cap is reached. A
   small change gets every test it reaches; a large one gets its closest.
   The report says where it cut and how many reached tests it left for
   bracket 2.
2. **Tests are mapped to symbols by static reference only.** The command
   uses tree-hugger's reference graph and collects no coverage. A test that
   reaches a change only by spawning a binary or through a dynamic call is
   not found this way; the file-to-test map and the full-package bracket
   cover it. Measured coverage may be revisited with real miss rates.
3. **The seam changed when existing tests or fixtures changed.** Besides a
   changed exported signature, the command treats a package's seam as
   changed when an existing integration test was modified or removed, or a
   golden file, snapshot, or embedded template or schema changed. An added
   test alone does not count. It is read from the diff and errs toward
   running dependents: a pure test refactor also triggers bracket 3.
4. **A `blast-radius` entry is a symbol name first.** The frontmatter list
   accepts names, paths with a symbol, and standalone paths or globs. A
   name may be short or qualified. Here is an example for a Darkmatter
   guide that documents the event record authors can inspect after a
   failure.

    ```yaml
    blast-radius:
        - UserEvent
        - UserEvent::title
        - darkmatter/lib/src/user_events/record.rs#UserEvent
        - darkmatter/user-events/**/event.md
    ```

    - a name with no file is looked up in the document's own package area;
      code outside it needs the file form. A document outside any package
      area or standalone package uses the file form for symbol names
    - `/`, `#`, glob syntax, or a recognized file extension identifies a
      path. A dotted symbol such as `Geometry.Point` can be a name. Use
      `./` to identify a file when its extension would be ambiguous
    - a name may be a module, meaning everything declared in it
    - an entry that matches more than one declaration is a finding that
      lists the candidates, raised every time the command runs, so a name
      that becomes ambiguous later is noticed. An entry that matches nothing
      is also a finding
    - DMLS completes symbol names for the key. That needs a completion
      source backed by tree-hugger's database, which DMLS does not depend on
      today
5. **Rust first, every language by design.** Phase one selects tests for
   Rust only. Everything is designed on the intent that every language
   tree-hugger supports is added, in this order (amended 2026-12-06; the
   first order had four groups):
    1. Rust
    2. JavaScript and TypeScript, chosen as the second because they differ
       most from Rust: a test is a call, not a declaration; there are
       several runners; imports resolve through configuration
    3. every other language tree-hugger supports, in one phase, built on
       what the first two taught

    This order is about test selection only. It is independent of which
    languages a binary carries (ruling 10).

    So the report, the test mapping, and the `blast-radius` frontmatter name
    no language or test runner in their shape: a test is reported with the
    runner that runs it and that runner's selector, and Cargo and nextest
    are the first runner, not the model. Until a language is added, a
    changed file in it is reported as changed with its tests not selected,
    never left out.
6. **The default base is the branch's work.** With no `--base`, the command
   compares against the point where the branch left the default branch, so
   commits on the branch and uncommitted edits both count. A separate job
   commits between phases, so "uncommitted only" would report nothing right
   after it runs. `--base` takes the same values as `hug blast-radius`
   (`head`, `upstream`, `default`, or a ref) to narrow it.
7. **Dependents are searched in the repository only.** Every package in
   the current repository is searched, across package areas, and nothing
   outside it. The report lists the exported declarations whose interface
   changed and says that consumers outside the repository were not
   searched.
8. **Both commands are named `blast-radius`.** `hug blast-radius` answers
   for the symbols of one package; `claudine blast-radius` answers for the
   whole change and is built on it. Each tool's docs say how they differ.

9. **Claudine registers a schema for `blast-radius`.** The frontmatter
   property gets a schema in `claudine/registration/`, published with the
   schemas Claudine already registers, so `md`, DMLS, and Claudine all read
   one definition. It declares the list and the three entry forms of ruling
   4, with a description for hover, and is where DMLS's symbol-name
   completion attaches. The work includes the schema file, its row in
   `claudine/docs/topics/schemas.md`, and a `docs/` example of a document
   that declares its blast radius.

Decided by the author on 2026-12-06.

10. **Languages are compiled in by tier.** tree-hugger's grammars add about
    30 MB to a binary, so a binary that links it chooses what it carries.
    Membership weighs how often a language is written against the size of
    its grammar:

    | Tier | Languages | Grammar size |
    |---|---|---|
    | Core | Rust, Python, Bash, JavaScript, TypeScript, Lua, Go | about 6 MB |
    | Extended | Core plus every other language (Zsh, PHP, C, C++, C#, Java, Scala, Swift, Perl) | about 30 MB |

    - each language is its own Cargo feature in tree-hugger and a tier is a
      list of them, so a tier is not special in the code
    - a changed file in a language that was not compiled in is still
      reported as changed with its tests not selected (ruling 5), so
      recognizing a language by its extension is never gated
    - Zsh is in Extended although the search treats Bash and Zsh as one
      family: its grammar is 4.5 MB and it is rarely a source language
    - a per-package build (an install or a release archive) keeps its tier.
      A build that selects both tiers can unify their Cargo features and
      carry every language
    - `hug` ships Extended; `md`, `dmls`, and `claudine` ship Core
11. **Claudine and tree-hugger share one cache database.** Claudine opens
    the cache the way `hug` does (`TREE_HUGGER_DB`, else
    `~/.tree-hugger.db`), so an analysis either tool stored serves the
    other. A user may have either tool installed or both:
    - each tool can create the database on its first analysis, regardless
      of which tools are installed
    - maintenance that keeps the database bounded runs from the library, so
      it happens with Claudine alone (`2026-12-06-cache-eviction`)
    - cache hits require the same analysis fingerprint, including the
      extractor revision and the compiled grammar for the file's language.
      Builds with different fingerprints can safely use the same database
    - the database is per user. CI may restore and save it as a cache
      within the appropriate trust boundary for source-derived data

Decided by the author on 2026-12-06, closing the open questions.

12. **tree-hugger finds the tests that read a file.** Which tests read a
    changed non-code file (a document, a fixture) is worked out by static
    analysis in tree-hugger, not taken from the CI planner's reader.
    - tree-hugger records, for each declaration, the repository paths its
      code names: a file embedded with `include_str!` or `include_bytes!`,
      a path joined onto the repository or package root, and a full
      repository path written as a literal. The record is part of the
      file's cached analysis
    - the existing reference search follows callers from that declaration
      to runnable tests, so a helper that opens a file selects the tests
      that reach the helper, not its whole test binary. With a helper
      `load_fixture()` called by 3 of a binary's 240 tests, a change to the
      fixture proposes those 3
    - Sniff supplies the roots the paths resolve against, and Darkmatter
      supplies the chain when a test reads a document that transcludes the
      changed file with `::file`
    - nothing is shared with CI code, so this feature does not depend on
      the CI planner or on its rewrite in Rust. The CI planner stays the
      only producer of CI scope, and the two may answer differently for
      the same file
    - the exclusion of the internal prompt folders is not hard-coded. A
      test behind a Cargo feature the default build does not enable has no
      runnable placement, which gives the same result in this repository
13. **The 200-test limit is one budget for the whole change.** The report
    stays a source-level list and builds nothing. An opt-in selection step
    in the test workflow reads the built test list in each affected area
    through the slice recipe and its host lock, matches and deduplicates
    exact runtime names, ranks them across areas nearest first, and cuts
    once at the configured limit.
    - with 130 reached tests in each of two areas, 200 run and 60 are left
      for bracket 2. A parameterized test with 214 cases can contribute 200
      exact names and leave 14
    - the selected tests run through the normal slice recipe in each area,
      which still checks its own limit
    - this needs a listing entry point on the recipe and the selection step
      in `prompts/_test-scope.md`. The listing is taken again before
      execution when the build has changed
14. **Symbol suggestions come from `suggest(...)` and a symbol function.**
    Every suggestion is offered through SimplifiedSchema's `suggest`
    constraint. The registered schema declares the entry type with a slot
    that calls a new expression function:

    ```yaml
    kind: schema
    types:
        symbol: string(suggest({{ get_public_symbols() }}))
    ```

    - **scope follows where the document lives.** A document inside one
      package is offered that package's symbols; a document at the
      package-area level (in this repository, `{package-area}/docs`) is
      offered the area's. The nearest enclosing of the two wins. A document
      outside both is offered nothing and uses the `path#Name` form
      (ruling 4). Schema slots gain the validated document's package and
      package area as an input so a shared schema can do this
    - **the list is capped**, starting at 5,000 names, the largest size
      measured as fast (26 ms for a completion request). A suggestion is
      advisory, so an author can always type a name that was not offered
    - **the list may be somewhat stale.** It is served from analyses
      already stored and need not re-read every source file on each
      request
    - **the list is ready in under 200 ms**, as a target for a responsive
      editor and not a hard limit, and **it is computed once per run**:
      one command evaluates `get_public_symbols()` at most once for each
      scope, however many documents and list entries use the type
    - **symbol queries are answered from a symbol index, not a file
      walk** (ruling 15)
    - **each language has a preferred set of kinds**, kept first when the
      cap applies. For Rust it starts as public functions, structs, and
      enums
    - **an empty `suggest` list is not an error**, and candidates are
      deduplicated without a quadratic scan. A failed lookup is recovered
      in the slot with `try(get_public_symbols(), [])`
    - every command that resolves the schema evaluates the slot, as slots
      do today; there is no editor-only evaluation rule
    - the expression functions are `find_symbol(glob)` (the first match),
      `get_symbols(glob)` (every match), and `get_public_symbols()`. They
      replace the earlier `symbol(name)` and `find_symbols(glob)`. No
      function reports an ambiguous name; the report's check of
      `blast-radius` entries does (ruling 4)
    - `find_symbol` and `get_symbols` take a glob or a query object, with
      the glob as shorthand for `{ name: "<glob>" }`, so a structured
      query such as `{ kinds: ["struct", "enum"], depends_on: ["FooBar"] }`
      can be added later without a rename. The first release accepts the
      glob and `name`
15. **tree-hugger answers symbol questions at the symbol level.** Seeing
    one file at a time is a limit of the parser, not of this design.
    Caching by file content stays where it serves the goal; a question
    about symbols is not answered by walking and hashing files.
    - tree-hugger records which files, at which content, make up each
      package. The cache has `package` and `file` tables and a write path
      for this that nothing runs today. With them, a name leads to its
      defining file through two indexed lookups, and "every public struct
      in this package" is one query. Without them, the cache can say which
      file *content* declares a name but not which path holds it now, and
      it also returns content from other checkouts and earlier versions
    - a name declared in many files (`new`, `render`) returns every
      current declaration with its path and kind
    - the index is designed for the whole query set even where the first
      release implements part of it. The intended fields are:

      | Field | Question it answers | What it needs |
      |---|---|---|
      | `name` | which symbols match this glob | facts from one file |
      | `kinds` | which are structs, enums, functions, … | facts from one file |
      | `commented` | which do, or do not, have a comment | facts from one file |
      | `docblocked` | which have a documentation comment | facts from one file |
      | `depends_on` | which symbols use the given symbol | links between files |
      | `dependants` | which symbols depend on the given symbol | links between files |

      More fields are expected. The first four are true of a declaration
      whatever the rest of the package says, so they stay valid while the
      file's content does. The last two need to know which reference
      points at which declaration, which changes when another file of the
      package changes
    - **the caching design is reopened and decided from spikes**, not
      from the present file-keyed layout. That work, its spikes, and the
      choice of whether links are stored are specified in
      `2026-12-06-symbol-index`, which this feature depends on. The
      earlier decision here to defer stored links (see "Performance") is
      open again until that spec decides it

## Repository scope and inputs

From any directory in a checkout, `claudine blast-radius` reports on that
checkout. In a Markdown expression, use the composing document's captured
repository context. A document composed from another checkout uses its own
admitted context. The command and `blast_radius()` default to `base: "default"`
and resolve it as `hug blast-radius --base default` does. All base names are
local Git lookups. An unresolved base fails explicitly and tells the caller
to supply a local ref. A run pins the base commit once and uses the same
current bytes for each file it reads. Staged, unstaged, and nonignored
untracked files follow the existing Tree Hugger comparison rules. Compare
both sides of a move, joining their evidence into one report when Git
identifies the move. Keep changed paths even when either side has no
declarations, grammar, or package.

Use Sniff for repository and package discovery. Keep the Cargo package
and target identity from Tree Hugger, including the manifest path, across
package areas. The enclosing package area groups results and gives the
launch directory for this repository's `just test` recipe. A repository
without this recipe still receives package and runner identities with
the selectors. Determine ownership for a deleted file from the base tree.
Report Git, manifest, read, parse, or unsupported-language limitations at the scope
they affect. A clean result is meaningful only for the scope that was
actually checked. A workspace manifest or lockfile without one attributable
owner is a workspace build input. Report affected packages where the
manifest or dependency change establishes them and show the rest as
requiring review.

## Choosing tests

Use the existing [local test workflow](prompts/_test-scope.md) for the
meaning of the three brackets. Update that prompt with this feature when
the replacement is ready. Keep the transition from source candidates to a
built test slice visible in the report.

1. **Start with tests inside changed packages.** Search references to depth
   2 by default, as the prompt does today. Include changed runnable tests at
   distance zero, tests reached through proven references, and directly
   reached name-only tests marked as leads. Include tests with known input
   reads in the same package. Use the nearest distance across all changed
   declarations, keep one witness for each evidence kind, and prefer
   stronger evidence at equal distance. Order file-input-only candidates
   after numbered distances. Use package, target, and test identity to
   break ties deterministically. An unplaced test remains evidence with its
   reason. The limit applies to the runnable slice, including any expansion
   of parameterized tests or a whole-binary selector. Ruling 13 says
   where the limit is counted.
2. **Run each changed Rust package in full.** List packages whose source,
   build inputs, manifests, tests, or owned test assets changed. A changed
   input with a known in-repository reader is visible even when no source
   declaration changed. A reader outside the directly changed packages
   gets a focused suggestion alongside these full runs, identified as a
   changed-input run. Use the normal package or area `just test` recipe
   for full runs. Preserve uncovered files and unselected languages so an
   empty candidate list cannot mean a package was verified.
3. **Search dependent packages when their shared interface changed.** Narrow
   suggestions to uses of the affected interface, retaining evidence for
   each consumer. A dependent with no trusted selector is a manual
   selection item. Keep the current workflow's guard on full dependent
   runs and the requirement to investigate a large dependent before
   running tests there. Bracket 3 excludes full runs already proposed in
   bracket 2. Tests for known file reads are still shown with their own
   evidence.

A package's **shared interface** includes exported declarations and output
that consumers can observe, such as diagnostics and serialized data.
Apply the author's conservative trigger from the diff. Treat exports added,
removed, or changed in signature or visibility as interface changes. Exclude
test-only declarations from the export check. An exported alias or
re-export added, removed, or redirected also counts, even
with an unchanged declaration header. Include changed or removed existing
integration tests and changed golden files, snapshots, and embedded
templates or schemas. An added test alone leaves the trigger unchanged.
Use target placement and input ownership to attribute a change to a
package. Recognize snapshots and golden files when ownership is established
by a known test or an explicit repository convention. Use the shipped-embed
facts for templates and schemas. For example, an edited diagnostic template
embedded in a library affects its consumers even when every Rust signature
is unchanged. Keep the triggering path and evidence in the report. If
inspection is incomplete and the interface could have changed, mark the
decision undetermined and leave the dependent packages for review. A plain
body edit with no trigger keeps the interface unchanged under this rule.
This is the local workflow's rule and does not schedule CI cells.

### Resolving Rust references across packages

Extend Tree Hugger's reference resolver, which currently stops at a
reference outside its package. Resolve Cargo dependency edges by manifest
identity. Use the dependency's name in the caller, which can be a rename,
and the target and visibility appropriate to the use. Follow proven
re-exports across in-repository packages, including indirect consumers
reached through a re-export. Use current manifests for current bindings.
For a removed export, use pinned-base manifests and bindings plus current
surviving uses, following the existing dangling-reference contract.
Qualified imports, method dispatch, or Cargo settings that the resolver
cannot prove produce leads or a coverage limitation. A shared spelling
alone cannot prove a relationship. Reuse captured sources and the existing
distance and evidence rules. A workspace that has no eligible Rust
resolver still gets a file-level report.

### Reading files used by tests

Tree Hugger is the source of known test reads (ruling 12). The
[CI test-input rules](docs/cicd/test-inputs.md) describe the spellings the
CI planner recognizes; start from the same three and the same deliberate
omissions, such as fixture names a test writes into a temporary directory
and paths built at run time. The consumer needs package identity, input
path, reader location, and the associated test selector, plus the
distinction between a test read and a shipped embed. Follow callers from
the reading declaration to tests with the existing distance and evidence
rules. Preserve indirect `::file` reads through Darkmatter's passive
reference graph. Consult current ownership for new and surviving readers
and historical ownership when attributing a removed input or embed. Only
current runnable placements can be suggested for execution. Absence from
this map leaves dynamic reads and process-spawning tests to the remaining
workflow. A reader whose callers cannot be narrowed is reported with its
whole binary as evidence, which can exceed the slice limit. The CI planner
remains the sole producer of CI scope and shares no code with this reader.

## Finding documentation to review

Use the supplied `document_roots` option when present. It is a list of
local directory references under the analyzed checkout, resolved through
biscuit-file. The CLI accepts the same list through repeated
`--document-root` options, with the launch directory as its source
context. By default scan root-level `docs/`, `README.md`, `.claude/skills/`,
and each detected package area's `docs/` and `README.md`. That includes
caller skills under `docs/use-skills/`. Explicit roots replace those
defaults. Inspect live Markdown
files once and keep the location of each piece of evidence. Use
Darkmatter's passive reference graph and raw frontmatter. Skip ignored
files, generated directories, nested checkouts, and targets outside the
checkout. Report unreadable documents as incomplete coverage. Inspect
static paths and code spans without composing documents, following dynamic
inclusions, or running their lifecycle actions.

- **Declared impact.** Interpret a literal `blast-radius` list on each
  scanned document. Resolve names by exact spelling in the document's
  package area, or the enclosing package in a repository without package
  areas. A short name or a qualified suffix must identify exactly one
  declaration in that scope. A document outside either scope uses
  `path#Name` for a symbol. For example, a root-level skill can name
  `darkmatter/lib/src/user_events/record.rs#UserEvent`. Resolve module
  names to the module and its declarations. Use biscuit-file for file and
  glob references. A glob matches paths, and `path#Name` identifies one
  declaration in one file. Configure implicit relative lookup to start at
  the repository root so a document moving between folders keeps the same
  matches. An explicit relative path is relative to the document. Check
  all entries, even on an empty diff.
- **Removed declarations.** Compare the selected declaration or path against
  both sides when it was removed or moved. A document that names a
  declaration found only at the base is flagged for review and receives
  an outdated-entry finding. This preserves the signal when documentation
  most needs an edit. If either side yields an ambiguous name, show the
  candidates for that side. Distinguish missing, ambiguous, malformed,
  and uncheckable entries, locating each at its YAML list item.
- **Inferred impact.** Report a changed file linked or transcluded by a
  scanned document, including an indirect read through a chain of static
  transclusions. Only a uniquely matched qualified code span is a symbol
  lead. A common short word in prose or an ambiguous code span contributes
  no symbol match. Retain multiple reasons on the same document so a
  declared link and an inferred lead can be inspected together.

## Command and report

`claudine blast-radius --base head` prints a summary and the proposed test
runs. `--depth <N>` accepts a positive integer. `--json` prints one
versioned report on stdout. It is the same data returned by
`blast_radius()`. Use the existing Claudine diagnostic
record for typed findings and the shared terminal components for its
human output. Start the human report with the pinned base, changed
packages, and coverage. Show the brackets in workflow order, then affected
documents and findings. Show a runnable argument wherever one is
available, with its launch area. For example, a nextest filter can be
passed as one argument to `just test-slice` from `darkmatter/`. Selectors
are data, and the caller is responsible for passing them as arguments.
Exit 0 when a report was produced, including findings and partial coverage.
An unrecoverable setup or output failure exits 1. Invalid command usage
exits 2. The human report and JSON both say when a search was unavailable.

| Report field | Contents |
|---|---|
| `version` | `1` for this repository report. The package-level Tree Hugger report retains its own version. |
| `base` | Requested name and resolved commit. |
| `changes` | Paths on each side, package ownership, language, and Tree Hugger's declaration changes and classes where available. |
| `brackets` | Ordered entries with package, area, runner, selection evidence and candidates, and run status such as `proposed`, `skipped`, or `needs_review`. |
| `documents` | Repository-relative paths, reasons, and source locations for matched entries, links, or mentions. |
| `coverage` | Scope and stage searched, skipped, or limited, with typed reasons. Includes unsupported languages, unsearched consumers, unplaced tests, any depth limit that hid candidates, and unavailable input rules. |
| `diagnostics` | Located findings with registered codes and typed detail. |

Keep selector identity under its runner. For example, nextest uses the
package, target kind and name, and exact test name or family matcher
from Tree Hugger. Expose the filter string alongside that identity. The
report may contain an unverified candidate selector or a full-package
suggestion without a narrow filter. An empty list carries the corresponding
coverage record. Sort all output deterministically.

A stale authored entry is a finding, and a failed expression call is a
catchable error. Register specific event codes and typed detail for new
failures. Reuse existing codes for existing read and permission failures.
For example, `blast-radius/missing-symbol` carries the authored `entry`,
`path` when supplied, and the document location when there is one.
`blast-radius/ambiguous-symbol` also lists the candidates. Document how
an author matches the code through `err.code` in a lifecycle `failure`
event, and expose the registered codes and their details to DMLS completion
and validation.

## Expression functions

The author chose Darkmatter built-ins so `md` and Claudine can use one
report and DMLS can know the return types without running Claudine.

| Call | Return value |
|---|---|
| `blast_radius(params)` | The versioned report. The optional object accepts `base`, `depth`, and `document_roots`. An omitted or empty object uses the CLI defaults. |
| `get_symbols(glob)` | An ordered array of current declaration records, each with its name, qualification, kind, repository-relative path, and source span, whose qualified names match the glob in the document's scope (its package, else its package area). Use `path-glob#name-glob` to query across areas or from a document outside an area. For example, `get_symbols("darkmatter/lib/src/**#*Event")` lists matching declarations under that source directory. No matches yields an empty array. |
| `find_symbol(glob)` | The first record `get_symbols(glob)` would return, in the report's deterministic order, or null when nothing matches. |
| `get_public_symbols()` | An ordered array of names, spelled as an author writes them in `blast-radius`, for the public declarations in the document's scope. Limited to the cap and preferred kinds of ruling 14, and served from stored analyses. An empty scope yields an empty array. |

Declare the result shapes in the function catalog. Use the Markdown
author's source context and existing read permissions, including before
probing candidate paths or opening inputs for a cached answer. Record
source files, manifests, listings, and missing paths that affect the
result. Use the existing observations for invalidation. `blast_radius()`
is volatile across requests because the Git comparison can change
independently of previously read sources. Evaluate it only during
effectful composition, with a passive check reporting its type and
deferring its value. A dry run, validation, or editor request must not
start a repository-wide Git comparison. The symbol functions need no Git
comparison and may run in those requests. An editor request never waits
on analysis: it is answered from what is already stored. The editor's
background worker may analyze and store what is missing, so a person who
has run no other command still gets suggestions shortly after opening a
document. The requirement is the experience (a prompt, useful list); it
does not restrict which process may fill the cache.

Put the shared report in the Darkmatter library, which already owns the
document inspection and is linked by Claudine. Tree Hugger supplies code
facts and Sniff supplies repository facts. Keep one provider boundary
with in-process computation as the default. A future Claudine host can
supply data from Rendezvous through that boundary, including coverage and
freshness. The first release works with the daemon absent. Align any
native SQLite dependency updates across the binaries sharing its binding.
Use the existing cache opening and failure behavior and the author's
grammar tiers. The measured full build adds 44.7 MB to the trial binary.
The Core cost of about 21 MB is an estimate.

## Schema and symbol completion

Publish a single open schema layer for the `blast-radius` property through
Claudine's registration, covering a list of strings and documenting the
entry forms. A non-null `blast-radius` key activates this layer, even
when the value has the wrong type and needs a schema diagnostic. A null
value follows the existing trigger convention and is treated as absent.
Apply the layer independently of host ownership. A skill with only this
property keeps the normal `md` host. A prompt keeps its Claudine events
and globals, and a document owned by another host keeps that ownership.
This is an additive, type-only use of registration. Give it explicit
opt-in behavior, keep current triggers identifying their hosts, and
honor existing precedence for local and inline schemas. Use the same
registered definition in Claudine's embedded path. Document the new
trigger behavior and cover old manifests, overlapping owners, and
`md compose` on a `blast-radius`-only document.

> **Reader's note.** An ordinary registered trigger selects its host.
> Reusing that behavior for this property would give a documentation page
> Claudine's lifecycle vocabulary and could make another host's document
> ambiguous. The additive layer lets the author declare impact while the
> original document keeps its behavior.

The earlier editor sample shows why suggestions must be scoped. There were
about 5,000 exported non-test symbols in each of the two largest areas and
about 1,900 types in each. The list drawn from 5,000 names took 26 ms
just to return, and 20,000 took 419 ms. Ruling 14 sets the mechanism: the
entry type is `string(suggest({{ get_public_symbols() }}))`, scoped to the
document's package or package area, capped, and ordered by preferred kind.
Give schema slots the validated document's package and package area,
allow a `suggest` list to resolve to nothing, and replace the linear
deduplication. A delayed, empty, or denied lookup leaves an ordinary
string field and cannot make it invalid. Report an unsupported language
or missing declaration when the author requests a blast-radius report.

## Acceptance and documentation

- Run the same fixture through the command and `blast_radius()` and compare
  report data, including an empty diff, a removed declaration, a known
  changed test input, and incomplete reference coverage.
- Cover renamed Cargo dependencies, re-exports, changed target placement,
  and a removed export with a surviving use. Include a same-spelling
  reference from an unrelated package to check that it remains unproven.
- Cover a changed fixture read through a shared helper, which proposes the
  tests that reach the helper and not the whole binary, and a file read
  through a `::file` chain.
- Cover source candidates that expand to more than the slice limit, a cut
  made once across two areas,
  selectors missing from the intended build, package and target collisions,
  and a dependent whose tests cannot be narrowed. Cover a body-only edit and
  a shipped template edit so the outer bracket decision is visible.
- Cover authored references within and outside an area, removed and
  ambiguous symbols, globs, passive transclusions, and a refused outside
  read. Check that an empty or failed suggestion list leaves validation
  passing, that a document in a package and one at the area level are
  offered their own scope's names, and that the new property preserves
  host selection.
- Document the command in Claudine, link it from the overview and the
  Tree Hugger command reference, and give examples of expression calls,
  report coverage, author findings, and registered schema behavior.
  Update the internal test-scope prompt and relevant caller skills with
  the landed behavior. Keep the CI rules and recipes documented where
  changed.

## Non-goals

- Running tests from the report or expression.
- Deciding operating-system risk. `prompts/_os.md` holds those criteria.
- Rewriting stale documentation.
- Implementing every query field of ruling 15 in the first release. The
  index design must admit all of them.
