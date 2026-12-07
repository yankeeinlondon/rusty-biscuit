---
kind: feature
created: 2026-12-06
status: draft-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
required-rulings: []
reviewed: false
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
open-rulings: []
---

# A symbol index for Tree Hugger

This is a first draft written from the author's direction on 2026-12-06,
while closing the rulings of `2026-12-04-blast-radius`. It states the goal,
what exists, the author's rulings, and the spikes that test what those
rulings assume.

## Why this exists

Tree Hugger's parser sees one file at a time, and the persistent cache
follows it: one stored analysis per file content. Questions people ask are
about symbols: where is `UserEvent` defined, which structs in this package
have no documentation, what depends on this function. Today each of those
starts by walking a package and hashing every file.

The author's direction:

- seeing one file at a time is a limit of the parser, not a design to
  follow. Caching by file content stays where it serves the goal
- capabilities should be strong and answers fast wherever possible
- the index is designed for the whole set of questions, even where the
  first release answers only some of them
- a rule should require a good experience for the person using the tool,
  not restrict which technical means may deliver it

`2026-12-04-blast-radius` depends on this work: its editor suggestions call
`get_public_symbols()`, which must return in about 200 ms (a target for a
responsive editor, not a hard limit) and is computed once per run.

## What exists today

The cache is one SQLite database per user
(`tree-hugger/docs/cache-design.md`).

| Stored | Detail |
|---|---|
| Each file's analysis, keyed by a hash of its content | An unchanged file is never parsed twice, in any checkout |
| Declared names per analysis | Name, kind, and scope, indexed by name |
| Exported, imported, and used names, and type members | One indexed table each |
| `package` and `file` tables that map a path to its analysis | Present, with a write path, but nothing runs it |

What it cannot do:

1. **Say which content is current.** A name lookup returns every stored
   content that declares the name, including other checkouts and earlier
   versions, with no path. Finding the file means hashing the package.
2. **Say which reference points at which declaration.** The cache knows a
   file mentions `FooBar`, not which `FooBar`. That is worked out again on
   every run.

Measured on 2026-12-06 (recorded in `2026-12-04-blast-radius`): a warm
dependents search over seven packages took about 133 s, every run reads and
hashes every file of the package, and the database reached 427 MB for
5,660 analyses in three days.

## The questions the index must answer

| Field | Question it answers | What it needs |
|---|---|---|
| `name` | which symbols match this glob | facts from one file |
| `kinds` | which are structs, enums, functions, … | facts from one file |
| public or not | which are part of the package's interface | facts from one file, plus re-exports |
| `commented` | which do, or do not, have a comment | facts from one file |
| `docblocked` | which have a documentation comment | facts from one file |
| `depends_on` | which symbols use the given symbol | links between files |
| `dependants` | which symbols depend on the given symbol | links between files |

More fields are expected. A query combines them:

```text
{ kinds: ["struct", "enum"], docblocked: false }
{ dependants: "UserEvent" }
```

The table divides the work. A fact from one file is true whatever the rest
of the package says, so it stays valid as long as the file's content does.
A link between files changes when another file changes: in Rust an `impl`
anywhere in a crate can change what a name means, so links are invalidated
by package, not by file.

A name is often declared in many files (`new`, `render`). Every answer
gives each current declaration with its path, kind, and source span.

## Rulings

Decided by the author on 2026-12-06.

1. **Links between symbols are stored, and an edit refreshes only what it
   can affect.** `depends_on` and `dependants` are answered by lookup.
    - an edit that leaves every declaration, export, and type member of
      its package as it was (a change to a function body, for example)
      redoes only the edited file's own links. The cache already stores a
      digest of each file's declared names, exports, and members; when
      those digests are unchanged across the package, no other file's
      links can have moved
    - an edit that adds, removes, or changes a declaration, export, or
      `impl` redoes the package's links in the background
    - while stored links are out of date, a query is answered by resolving
      the files that mention the name, as the search does today, and the
      result says it was answered that way. A stale link is never returned
      as current
    - the Rendezvous daemon is expected to keep the index fresh once it
      runs: it can watch for edits and redo links before anyone asks. The
      design leaves that role open through one refresh entry point, and
      works with the daemon absent
    - if a spike shows an assumption below does not hold for some
      relation, that relation alone falls back to being worked out for
      each query
2. **The schema is designed first, and the three related specs wait for
   it.** The database format will change. The design covers the
   longer-term needs, and functionality that uses it is brought in by
   stages.
    - `2026-12-06-cache-eviction`,
      `2026-12-06-blast-radius-search-loops`, and
      `2026-12-04-runnable-test-dependents` are complete as specs
      (rulings closed, reviewed, planned) and were written for the
      file-keyed cache. None is implemented until this design is
      complete; the author then evaluates each against it
    - the order is: spikes, schema design, evaluation of the three specs,
      then staged delivery
    - this spec's output is therefore the schema and the stages, not a
      first release of every query

## Spikes

Each runs on this repository, on one host, and records what was measured
and what was estimated. Ruling 1 assumes three things the spikes test:
that unchanged declaration digests prove other files' links are unmoved
(including declarations a macro generates), that redoing the largest
package in the background is tolerable, and that the link table fits the
size limit of `2026-12-06-cache-eviction`.

1. **Size.** Build a trial table of symbols and a trial table of links
   between them for the whole repository. Report row counts and bytes, and
   the growth an afternoon of edits causes.
2. **Upkeep.** After a one-file edit, measure what it costs to bring the
   links of that file's package up to date, for a small package and for
   the largest. Compare re-deriving the whole package with re-deriving
   only what the changed file can affect.
3. **Speed.** Against the trial index, time each question above for the
   two largest package areas: every public symbol of a scope, a name to
   its file, the dependants of a widely used symbol, and the symbols with
   no documentation. Compare each with the 200 ms target.
4. **First use.** Time how long a person who has run nothing waits for the
   first useful answer in the largest area, and what can be shown before
   the analysis finishes.

## What the design must settle after the spikes

- an identity for a symbol that survives an edit to another part of its
  file, so links and documents can refer to it
- who may fill the index, and when. The experience required is that a
  request is answered from what is stored and never waits on analysis,
  and that someone who has run no other command still gets an answer
  shortly after
- how a result reports that it is stale or incomplete, so an empty answer
  is never read as "nothing matches"
- how the index stays within the size and removal rules of
  `2026-12-06-cache-eviction`, which treats recorded paths as a non-goal
  and maintains the same tables
- the query interface: the expression functions `find_symbol`,
  `get_symbols`, and `get_public_symbols` in `2026-12-04-blast-radius`
  take a glob or a query object, and `hug` should answer the same
  questions

## Non-goals

- Answering every query field in the first release. The design must admit
  all of them.
- Replacing the parser, or analyzing files in a way that needs a compiler.
- Consumers outside the repository.
