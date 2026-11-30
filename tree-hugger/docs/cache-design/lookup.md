# How a Lookup Is Decided

Part of [Tree Hugger's Persistent Symbol Cache](../cache-design.md).

The [cache page](../cache-design.md#when-a-stored-analysis-is-used) gives the
four outcomes of a lookup. This page gives the full decision, which sections
a query reads, which analysis passes can widen a stored analysis without
parsing the file, how a result is narrowed and finished, how a write merges
with what another run stored, and how test flags survive a change of package
layout.

## The decision

A request names the symbol **kinds** it wants (functions, types, …) and the
**capabilities** it needs: the analysis results beyond the declarations
themselves, such as containment, references, docs, flags, metrics and
diagnostics ([The File Index](../symbol-records/file-index.md#capabilities)).
Each command asks only for its own: `functions` for functions, methods and
constructors; `classes` adds containment; `lint` adds diagnostics;
`--json-full` asks for every capability.

```mermaid
flowchart TD
    Q["query(file, kinds, capabilities)"] --> DB{"database usable?"}
    DB -- no --> U["Miss(Unavailable): analyze in memory,<br/>write nothing"]
    DB -- yes --> RS["read the analysis row and only<br/>the sections this query needs"]
    RS --> V{"stored, every frame intact,<br/>current wire version, consistent<br/>with coverage and source?"}
    V -- no --> M["Miss: parse, run the query"]
    V -- yes --> D{"stored diagnostics made<br/>under the current rules?"}
    D -- no --> X["treat diagnostics<br/>as not computed"] --> K
    D -- yes --> K{"covers every<br/>requested kind?"}
    K -- no --> WK["WidenedKinds: parse once for the union<br/>of stored and requested kinds and capabilities"]
    K -- yes --> C{"covers every<br/>requested capability?"}
    C -- yes --> H["Hit: no parsing, no analysis"]
    C -- no --> P{"missing work needs<br/>only the stored records?"}
    P -- yes --> WR["WidenedCapabilities { parsed: false }:<br/>read the remaining sections,<br/>run those passes over the records"]
    P -- no --> WP["WidenedCapabilities { parsed: true }:<br/>parse, analyze for the union"]
    M & WK & WR & WP --> W["write, merged with the coverage stored now"]
    U & H & W --> N["narrow the result to exactly<br/>what was requested"]
    N --> F["finish: apply the file-wide test rules,<br/>prefix qualified names,<br/>apply the predicates"]
```

A hit writes no analysis; it records, in batches, that the analysis was
used. The one exception is a damaged name index: when a served analysis has
an index whose marker is missing or no longer matches, that index is rebuilt
as part of the hit (see
[Damaged name indexes](./robustness.md#damaged-name-indexes)).

## Which sections a query reads

The [sections](./entry-format.md#sections) are read independently, and a
query reads only those its result can depend on:

| Section | Read when |
|---|---|
| Items | always |
| Imports | the query needs imports: `imports`, or a capability that implies it (`reexports`, `occurrences`, `references`, `diagnostics`) |
| Docs | the query needs documentation (`--json`, `--jsonl`, `--json-full`, `--comments`) |
| Metrics | the query needs metrics (`--undocumented` reads them) |
| Locals | the query can select local records (`hug symbols --all-scopes`, `--json-full`), or it needs references, whose owners and targets may be locals |
| Occurrences | the query needs references |
| Diagnostics | the query needs diagnostics |
| Comparison | the query needs comparison facts |

So `hug functions` and `hug functions --count` decode the Items section
alone, however many locals, doc comments, imports and occurrences the stored
analysis holds, and damage confined to a section a query does not read
neither slows nor fails it: the next query that reads that section refuses
the analysis and recomputes it. A widening that runs passes over the
stored records first reads the sections it skipped, at the same generation.

## Widening without a parse

Some passes work from the stored records alone, so adding them to a stored
analysis is a `WidenedCapabilities { parsed: false }`:

- the docs pass;
- the semantic pass, when occurrences are stored (the reference edges alone
  cannot tell a proven self-call from a same-named one);
- containment, when every kind is stored (a member's owner can be of any
  kind) and the file is neither Rust nor Swift. A Rust impl member's owner is
  its impl's resolved self type and a Swift extension member's the
  extension's resolved owner, which no record retains (see
  [Declared Type Relations](../type-relations.md#rust-impls)).

References, occurrences, diagnostics, flags and metrics need the syntax tree
(attributes, the declaration's parameter list), so they parse the file; the
definitions query runs again with them, because binding and semantic lint
consume its live result. A flag-only widening, such as `hug --json` after a
terminal listing, is therefore a partial hit that parses once, never a miss.

For example, over one unchanged `lib.rs`:

| Run | Stored before | Outcome | Stored after |
|---|---|---|---|
| `functions` (functions, methods, constructors; declarations) | nothing | Miss | those kinds; `declarations` |
| `types` with containment | function kinds | WidenedKinds (one parse) | function and type kinds; `declarations`, `containment` |
| `functions` again | as above | Hit | unchanged |
| `types` with containment and references | as above | WidenedCapabilities, one parse | same kinds; adds `references` and an Occurrences section |

And over a file whose stored analysis covers every kind with `declarations`
only, a request for structured docs runs just the docs pass over the stored
records (WidenedCapabilities, no parse) and stores the analysis with both.

## Writing back

Every outcome but a hit stores what it computed. The coverage written is the
query's own on a miss, and the union of the stored and the requested coverage
on a widening, so a stored analysis only ever grows until the file changes.
A query that selects no kind stores nothing.

Another run may have stored the same analysis since this one read it, so the
writer compares coverages again inside its write transaction:

```mermaid
flowchart TD
    W["write coverage C"] --> S{"stored now?"}
    S -- "nothing" --> N["store C"]
    S -- "the damaged generation<br/>this run read" --> N
    S -- "covers C" --> K["keep the stored analysis<br/>(record its use)"]
    S -- "covered by C" --> R["replace it with C"]
    S -- "incomparable" --> U["analyze the file for C ∪ stored,<br/>write again"]
    U -->|"up to 3 attempts"| S
    U -->|"still contended"| E["write error: contended;<br/>the stored analysis is theirs"]
```

Two coverages are **incomparable** when neither holds every kind and
capability of the other: one run stored functions with references while
another stored types. Diagnostics made under another diagnostics fingerprint
count as not covered, but only a writer that brings diagnostics can displace
stored ones. A damaged analysis a run found is replaced whatever its
coverage, provided it is still the stored generation.

The caller's result never waits on the merge: it is the result of the
caller's own query, already complete, and any write failure is reported
beside it (`CachedQueryResult::write_error`, printed under `--verbose` as
`cache: <path>: write failed: <error>`).

## Narrowing

Every result is **narrowed** to the request before it is returned: kinds that
were not asked for are dropped, and relations, occurrences and coverage,
semantics, parsed docs, export targets, diagnostics, flags, metrics and each
record's `provenance.parse_pass` are reduced to what the requested
capabilities produce. A narrow request served from a wide stored analysis is
therefore identical to an uncached run of the narrow request.

## Finishing

Only then is the result **finished** (`SymbolQueryResult::finish`, the same
step an uncached query ends with): every qualified name that is not
namespace-rooted gets the query's prefix, and the query's predicates drop the
records they do not match. The analysis is stored before this step, so it
holds in-file names and every record of its covered kinds:

```text
stored record:        "qualified_name": "Square::area"
scan root repo/:      src/shapes.rs#Square::area
scan root repo/src/:  shapes.rs#Square::area        (same analysis, a Hit, same ID)
```

## Test flags: source facts are stored, file-wide rules are not

`visibility.is_test` has two kinds of input, and only one of them is in the
cache:

| Input | Example | Stored? |
|---|---|---|
| A test attribute on the declaration | Rust `#[test]`, Java `@Test`, C# `[Fact]` | yes |
| Rust `#[cfg(test)]` / `#![cfg(test)]` containment | `mod tests { fn helper() {} }` | yes |
| A test file name | Go `*_test.go`, Python `test_*.py`, JS/TS `*.spec.ts` | no |
| A Rust file below its package's `tests/` | `tests/sample.rs` with a `Cargo.toml` above it | no |

The first two come from the source, which the key hashes. The other two
depend on the path, which is not a key input: two identical files, one named
`helper.go` and one `helper_test.go`, share one stored analysis. The Rust
package rule also depends on which directory above the file holds the
nearest `Cargo.toml`, and that can change while the file does not: add a
manifest above an unchanged `tests/sample.rs` and its declarations become
tests; add `tests/Cargo.toml` and `tests/` becomes a package of its own, so
they stop being tests. A stored flag would keep the old answer on every hit,
and one entry is shared by every path and checkout holding the same bytes.

So the file-wide classification is an explicit input of the source, not of
the entry. It is decided once, when the `SourceFile` is built, from the tree
the bytes come from:

- a file read from disk is classified by today's checkout;
- a historical file (`SourceFile::from_historical_bytes`, such as a base-side
  blob of a comparison or a removed file) is classified by the tree it was
  committed in. Its caller says which directories held a `Cargo.toml` there;
  `hug blast-radius` and `--changed` answer from the pinned base commit, so a
  removed `tests/old.rs` is a test when the base had a `Cargo.toml` above it,
  whatever the checkout holds now.

`finish` applies that one captured value to every flagged result, uncached,
cold or warm, before the predicates (`--tests-only`, `--exclude-tests`) read
the flag:

```text
stored record (tests/sample.rs):  "is_test": false     (no attribute, no cfg(test))
no Cargo.toml above:              helper  is_test false   (Hit)
Cargo.toml added at the root:     helper  is_test true    (Hit, same analysis)
tests/Cargo.toml added too:       helper  is_test false   (Hit, same analysis)
base blob, base had Cargo.toml:   helper  is_test true    (Hit, whatever the disk holds)
```

A finished result reused through `SymbolQueryResult::narrowed` (what
`hug --prelude` does) keeps the classification its source was read with:
`finish` remembers which records only the file-wide rule made tests and
undoes exactly that before applying the same value again, so a filtered
result narrows to the same predicates as well. To follow a layout change,
read the file again.

```text
tests/probe.rs: pub fn helper() {}  #[test] fn marked() {}
read under Cargo.toml:               helper true   marked true
Cargo.toml removed, then narrowed:   helper true   marked true   (same source)
read again:                          helper false  marked true
```

The rule costs one file-name check and, for Rust, one `Cargo.toml` probe per
directory above the file, once per `SourceFile`.

## Related pages

- [Tree Hugger's Persistent Symbol Cache](../cache-design.md): the cache page.
- [Stored Analyses and Their Key](./entry-format.md): the key, the coverage
  and the sections.
- [Damaged Stored Analyses](./robustness.md): which damaged data is refused.
- [Deprecation and test flags](../symbol-kinds-and-visibility/documentation-flags-and-metrics.md#deprecation-and-test-flags): how test
  flags are decided.
