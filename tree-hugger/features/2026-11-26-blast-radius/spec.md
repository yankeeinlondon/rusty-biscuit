---
kind: feature
name: blast-radius
date: 2026-11-26
status: human-in-the-loop
area: tree-hugger
packages:
  - tree-hugger
  - tree-hugger-cli
  - sniff
depends-on:
  - 2026-10-08-scoped-references
  - 2026-10-09-changed-files-filter
  - 2026-10-11-reexports-all-languages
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
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-26"
review_iterations: 0
implemented: false
needs_rulings: true
required_rulings:
  - Decide how far to trace references to removed symbols through old import paths.
---

# Spec: Symbol Blast Radius and `hug blast-radius`

## Problem

Tree Hugger can list the declarations in changed *files* (`--changed`) and
the references to one declaration inside its own file (`hug refs`). It cannot
answer the two questions a developer or agent asks before committing or
reviewing:

1. Which symbols did I actually change?
2. Which other symbols depend on them?

`--changed` reports a changed file whole and never reads source from a
commit, so one edited function lists every declaration beside it. References
stop at the file boundary, so a caller in another file is never found. The
only cross-file resolution today is the Rust `--prelude` lookup.

## Goal and boundaries

Add a library capability, exposed as `hug blast-radius`, that:

- compares the working tree with a base commit and reports each **changed
  symbol** (added, removed, modified);
- reports the **dependents** of those symbols, in the same file and across
  the files of the current package, each with the evidence that supports it;
- keeps a persistent cross-file index so the second question stays fast;
- gives `hug refs` the same cross-file resolution, so the two commands share
  one reference model.

This feature replaces the per-file JSON cache with one store that can also
look up names across files. It extends `hug refs` to search the selected
declaration's package when the language has a resolver.

```bash
hug blast-radius                      # working tree vs HEAD, current package
hug blast-radius --base upstream      # vs the merge base with the branch's upstream
hug blast-radius --base default       # vs the merge base with the remote default branch
hug blast-radius --base v1.4.0        # vs an explicit local ref
hug blast-radius --no-dependents      # changed and removed symbols only
hug functions --changed               # only the functions that changed
hug functions --changed-files         # every function in a changed file
hug blast-radius --depth 2 --json     # dependents of dependents, as JSON
```

The `tree-hugger` library owns the comparison and reference reports, the
`sniff` library owns Git discovery and reads, and `tree-hugger-cli` parses
arguments and renders. The search covers one package in one checkout and
uses local data. Method calls on values of unproven type stay name-only,
and choosing tests from the report is a separate task.

## Choosing the base

Use `--base` to choose what `hug blast-radius` compares with the **on-disk
working tree**. Git supplies candidate paths from the base-to-`HEAD` diff,
the staging area, unstaged edits, and nonignored untracked files. The symbol
comparison uses the on-disk bytes. A staged edit that was undone on disk
can still select a file in `--changed-files`, but yields no symbol change
when the disk contents equal the base.

| `--base` | Base commit |
|---|---|
| `head` (default) | `HEAD`: uncommitted changes only |
| `upstream` | merge base of `HEAD` and the current branch's upstream tracking ref |
| `default` | merge base of `HEAD` and the remote's default branch (`origin/HEAD`'s target) |
| any other value | that local ref, tag or commit, compared directly |

- `upstream` and `default` use the **merge base**, so commits that landed on
  the other branch after this one forked are not reported as this branch's
  changes.
- For `default`, use the local symbolic ref `refs/remotes/origin/HEAD` and
  its target. If either is missing, report how to supply an explicit local
  ref. `upstream` uses the branch's configured tracking ref, including a
  local branch if configured that way. There is no network lookup.
- The report includes the requested base, the selected ref when available,
  and the full ID of the commit used. The default branch's tracking ref can
  lag behind the remote. For unrelated histories, missing history that
  prevents finding a common ancestor, or multiple best common ancestors,
  report the cause and accept an explicit base on the next invocation.
- `upstream` on a branch with no upstream is an error that names
  `--base default`; it does not substitute silently.
- The keywords are lowercase. Bare comparison flags and explicit `head`
  accept an unborn `HEAD` as an empty base. Uppercase `HEAD` remains a Git
  ref and fails on an unborn branch. An explicit valid commit still works
  there. `upstream` requires a checked-out branch, and both merge-base
  forms require a `HEAD` commit. A branch literally named `head`,
  `upstream`, or `default` can be selected as `refs/heads/<name>`.

In `sniff`, extend the base selector to support the new keywords. Share
one resolution between the file set and the chosen committed tree. Preserve
the file-only API's cost of one status walk and an optional tree comparison.
[ChangedBase](../../../sniff/lib/src/filesystem/git/types.rs)

For symbol comparison, open the resolved commit once with Sniff's committed
tree reader and open only the base paths the request needs. Keep native
Git paths through matching and reads. An unrepresentable path is an
explicit file error. Repository, base, and index errors stop the run before
source analysis. An object-read error encountered later stops the run before
report output. [committed_tree_at](../../../sniff/lib/src/filesystem/git/committed_tree.rs)

Move the checkout-ownership checks from
[tree-hugger-cli's changed-file selector](../../cli/src/changed.rs) into
`tree-hugger` so all changed modes share the rules for aliases, nested
repositories, submodules, and linked worktrees. Pin the Git base for each
request. The disk side reads each eligible source once and reuses those
bytes for the comparison and its reference evidence. Concurrent edits to
other files can still produce a report that spans more than one disk state.

## Changed symbols

For each eligible changed path, compare the committed source with its
on-disk counterpart. Extend the `tree-hugger` library's
[SourceFile](../../lib/src/file/source_file.rs), which holds the bytes and
language used for analysis, to accept bytes and a logical historical path
without looking that path up on disk. An absent side represents an addition
or removal. An unreadable or unsupported side is a file error if it should
have supplied source. Read regular blobs exactly as Git stored them. The
comparison runs no checkout filter drivers and does not follow committed
symlinks through today's checkout. Line endings are the one exception: when
Git's configuration converts them for a path (`core.autocrlf`, `text` and
`eol` attributes), apply the same conversion to the on-disk bytes before
comparing, as Git does when it decides whether a file is modified.
Otherwise every multi-line string literal in a CRLF checkout would differ
from its LF blob and be reported as a body change. Use current scanner rules on the disk
side and the same file, language, and exclusion filters on deleted base
paths, using the base tree for path-dependent facts such as package layout.

### Matching

A declaration in the base is matched to one in the working tree by the parts
of its identity that do not depend on location. The stable key's ordinal
alone is not enough: `Display::fmt` and `Debug::fmt` on one type are
`X::fmt::0` and `X::fmt::1`, so inserting an `impl` renumbers the rest.
Matching therefore runs in this order:

1. **Key:** language, kind, in-file qualified name, and the written trait
   from the enclosing implementation header when present. A type's own
   `implements` list is part of its signature, where an added interface
   belongs in a `modified` record. A member's implementation context comes
   from its syntax, even when its public record has no `implements` list.
2. **Within a group that still shares a key** (`#[cfg(unix)]` and
   `#[cfg(windows)]` twins, `impl IntoIterator for X` and `for &X`, C++
   overloads): pair equal declaration fingerprints first. Break ties using
   attached documentation and source text before source order, so inserting
   a duplicate does not reassign another declaration's documentation. Then
   pair equal header fingerprints and finally pair the leftovers in source
   order.
3. Whatever is left unpaired is `added` or `removed`.

This preserves unchanged declarations when their ordinals shift. A group
with several edited overloads can still be ambiguous. Source-order pairing
is deterministic, but does not establish declaration identity outside the
comparison.

> **Reader's note.** The existing Git path API returns renames as additions
> and deletions. Pair a deleted source with an added source only when exact
> bytes and matching language identify one pair in the active scope. Compare
> its declarations using their respective paths and report the move once as
> a `file_level` entry with both paths. Edited or ambiguous moves remain
> additions and removals. This keeps ordinary changed-file scans cheap and
> makes a move visible even when the declarations themselves are unchanged.

### What counts as modified

A matched declaration is `modified` when its signature, body, or attached
documentation changes. Fingerprint the signature and body independently
with BLAKE3 via `biscuit-hash`. Hash the syntax shape and unambiguously
delimited significant leaf text. Ignore ordinary comments and layout
outside tokens, while retaining literal contents and changes to syntax
caused by layout, such as Python indentation or JavaScript line breaks.
Compare the extracted content of attached documentation separately,
including language-specific doc attributes. Keep these fingerprints and the
attributed source ranges in a comparison section so a warm comparison can
reuse the syntax work.

`--include formatting-changes` adds the matched declarations whose
fingerprint is equal but whose source text differs (whitespace, line breaks,
ordinary comments), as class `formatting`. They never have dependents
listed: nothing that uses the declaration can be affected.

The classes tell the reader which part of a declaration changed. A
signature edit may break callers, and a body edit may affect their behavior.

| Class | Meaning |
|---|---|
| `signature` | the declaration header differs (name aside): parameters, return type, generics, modifiers, visibility, declared relations |
| `body` | the declaration's own implementation differs |
| `docs` | the attached documentation differs |
| `formatting` | only whitespace or ordinary comments differ; reported only under `--include formatting-changes` |

Report all applicable classes, ordered `signature`, `body`, then `docs`.
The listing uses the first as its heading. Use `formatting` only on its own.
For example, adding a parameter and updating the doc comment yields
`[signature, docs]` and matches either class filter.

### Attribution

- Compare a container's own header and body after excluding the declaration
  ranges and attached documentation of its reportable members. A member
  edit, insertion, removal, or reordering alone leaves the container
  unchanged. Report the container too when its own header or code changes.
- The blast-radius report attributes local code, such as a variable or
  nested closure, to the nearest enclosing item or member. On the
  declaration commands, also compare local records when the command's
  normal kind and scope selection includes them. For example,
  `hug symbols --changed --scope local` can select a changed local, and
  `hug functions --changed` can select an edited nested function. This
  additional comparison leaves the enclosing declaration's classification
  intact.
- Enum variants and fields are declarations in their own right, but their
  recorded span today is the name token alone (`Io` for
  `Io(std::io::Error)`), so an edit to a variant's payload or a field's type
  cannot be seen on the record. This feature extends the declaration span of
  variants and fields to the whole member and retain the name-token span
  separately for binding and highlighting. A payload or type edit is a
  `signature` change. Bump the extractor revision and add a cache-upgrade
  case. This implements the documented whole-declaration span contract.
  Call out the corrected bounds for JSON consumers that highlight members.
  [Symbol record source spans](../../docs/symbol-records/fields.md)
- Changed source outside all declarations, such as imports or file-level
  statements, produces one `file_level` entry per file. Compare that source
  with the same formatting rules. Such an entry carries paths and changed
  ranges where available. It has no symbol, classes, or dependents.
- A symbol renamed in place is one `removed` and one `added` record. When
  exactly one removed and one added declaration of the same kind and
  enclosing context share the same nonempty body fingerprint, each names
  the other as a `likely_rename`. The hint leaves both change records intact.
- A candidate source file that cannot be read or parsed reliably is
  `unanalyzable`. This includes a recovered syntax error on either side:
  recovery can hide declarations and manufacture removals. Report the
  failing side and path, continue with other files, and exit `1`. This
  also refuses a valid file the grammar cannot parse; in this repository
  that is 3 of 5,950 Rust files, and the other grammars were not measured. This
  rule applies to symbol comparison. Ordinary declaration and lint commands
  retain their existing recovery behavior.

### `--changed` on the declaration commands

Today `--changed` on `functions`, `types`, `symbols` and `classes` selects
whole files: every declaration in a file Git reports as changed, about 17
times more than actually changed in the measured history. With changed
symbols available, the name is given the meaning it suggests:

| Flag | Selects |
|---|---|
| `--changed[=BASE]` | declarations that are `added` or `modified` against the base (formatting-only edits excluded) |
| `--changed-files[=BASE]` | every declaration in a changed file: today's `--changed`, renamed |

- `--changed` composes with existing declaration selectors and filtered
  output modes, including `--stats`, `--tree`, and export formats. For
  `classes`, show an unchanged container as context when a member matches,
  and keep unchanged members out of the change selection and its totals.
  Apply the same rule when a declaration outline needs a parent for context.
- `--json-full` promises a complete index for each selected file. It remains
  available with `--changed-files` and rejects `--changed`, as it rejects
  other symbol selectors. Both changed flags still conflict with `--prelude`.
- These commands list current declarations, so a removed symbol cannot
  appear; removed symbols are reported by `hug blast-radius` only.
- In `--json` and `--jsonl`, add change metadata to selected declarations at
  the report level. Keep the reusable symbol record schema independent of
  the comparison. A context-only container has no change metadata.
- The flags conflict with each other. `--changed-files` keeps the existing
  file selection and current-content scan. Only `--changed` analyzes the
  base source and can reuse its cached analysis. Both accept base values
  with `=` and preserve the valid empty-report behavior.

## Dependents

A declaration depends on a changed symbol when its code refers to the
symbol or its `extends` or `implements` clause names the symbol. Keep the
source span and written reference as evidence, including for a type
relation. Count a relation and an occurrence at the same reference site
once. A reference without a declaration owner belongs to its recorded
region, which may be file-level code, an anonymous callable, or an
initializer. A re-export carries the reference through to the original
declaration without adding a step to the dependency distance.

The tier describes how strongly the report can connect a written reference
to a declaration. It describes a source-level binding. For example, a
method can be declared by an interface while a different implementation
runs at runtime.

| Tier | Evidence |
|---|---|
| `established` | existing lexical lookup or the new resolver proves the reference binds to the declaration in the same file |
| `resolved` | an import, written path (`crate::a::f`, `Type::f`, `Enum::Variant`), or supported receiver form uniquely identifies a declaration in another file |
| `name_only` | the same name is used, but the reference is ambiguous or unresolved |

- When a changed symbol has name-only candidates in at most five files they
  are listed like the other tiers; above that the report prints one line
  with the number of occurrences and files, and `--include name-only` lists them.
  Measured over this repository, 86% of changed symbols fall under the
  threshold, while a changed method named `new` has 11,300 candidates in 785
  files. The JSON report always carries the counts and carries the list
  under the same rule.
- Apply each language's existing name normalization and check the kind of
  reference and any explicit qualifier before suggesting a same-name
  declaration. Exclude references known to bind elsewhere, including
  locals with no record and imports proven to reach another target. Use
  the normalized names in the lookup index and preserve the written names
  in the evidence. Follow import aliases even when the written use does
  not share the declaration's name.
- **Member uses are resolved from declared types, never inferred.** See
  [Member access](#member-access). Fields resolve well this way; methods
  mostly do not, and a changed method says so in one line, so an empty
  `resolved` list is not read as "no callers".
- Mark a surviving reference `dangling` when the evidence uniquely
  identifies a removed declaration and proves the current lookup has no
  target. For this flag, the evidence tier distinguishes a same-file or
  cross-file binding to the base declaration. A surviving binding to a
  replacement rules out a dangling result. The amount of old import
  resolution needed is an [open question](#open-questions).
- `--depth N` follows dependents up to `N` steps, starting at one by
  default. Traverse only proven edges, and expand each declaration at its
  shortest distance to keep cycles finite. For several shortest paths, use
  the strongest of their weakest edges. Name-only suggestions appear only
  for direct references to the changed symbol. A region without a
  declaration owner can appear as a result and ends that path. Deduplicate
  owners by file and declaration ID or by file and owning span, and retain
  distinct evidence sites. An edge directly back to the changed symbol can
  show recursion at distance one without expanding it again.
- `--no-dependents` skips package indexing and reference analysis for the
  comparison. `--count` does the same because it counts change entries.

### Package scope

`hug blast-radius` uses the invocation directory's nearest package in the
active checkout. Reuse the `tree-hugger` library's
[find_package_root](../../lib/src/package/tree_package.rs), which skips
workspace-only manifests. When there is no enclosing package, use the
invocation directory and label it as a directory scope. In either case,
exclude nested packages and independent checkouts. A workspace root
without its own package therefore does not combine separate packages in one
report. Run from the package you want to inspect.

File, language and declaration filters for `hug blast-radius` narrow the
changed declarations reported. The dependent search uses the full eligible
scope, including tests. For example, `--file src/parse.rs` can report a
caller from `tests/parse.rs`. `hug refs` likewise uses its existing file
filters to select the declaration, then checks that declaration's own
package. Outside a Git checkout, `hug refs` still works from the source
scope it discovers. The declaration commands keep their existing explicit
file selection rules, including eligible files elsewhere in the active
repository. Reports name the actual scope and show any files or reference
forms that could not be analyzed.

### Member access

A use of a field or method through a value (`p.x`, `p.run()`) can only be
tied to a declaration by knowing the type of `p`. Tree Hugger does not infer
types, but a type is often **written**, and a written type is evidence:

| Form | Receiver type comes from |
|---|---|
| `self.x`, `self.f()` (`this` in other languages) | the enclosing type |
| `p.x` where `p` is a parameter | the parameter's declared type |
| `p.x` where `p` is a local with a declared type | the declaration |
| `p.x` where `p` is initialized by a struct literal or by a constructor whose declared return type is the type itself | the initializer |
| `a.b.x` | each step's declared field type |
| struct literal `P { x: … }`, struct pattern `P { x, .. }` | the written type name |

Resolve the written type through [import resolution](#import-resolution).
Strip a reference or unwrap a standard pointer only when the resolver can
prove the language's built-in access rule or the wrapper's identity. A
written type can establish a unique member declaration under the language's
lookup rules. Ambiguous traits, dynamic lookup, unproven overloads, and
receiver types the analysis cannot establish stay `name_only`. This
includes an unannotated local bound to an ordinary call result.

For this to work, **field uses become occurrences**, which they are not
today (`p.x` records only `p`): field reads and writes, struct-literal
initializers and struct-pattern fields are recorded with the member's name
and the receiver as written. In the sampled Rust code this would add
about 8% to the occurrence count, and 77% of uses fit syntactic forms the
prototype considered amenable to resolution. See the limits under
[Encoding, sections and store overhead](#encoding-sections-and-store-overhead).

The same layer serves methods and is shared with `hug refs`. For methods it
proves much less (most receivers are call chains or unannotated locals), and
that limit is reported, not hidden.

### Import resolution

Both commands use the same package-level resolver. `hug refs` gains a
`resolved` group for incoming references and can identify cross-file
targets in `--callees`. Preserve declaration selection, call filtering,
and the meaning of the library's file-local
[Occurrence](../../lib/src/shared/schema_v2/occurrences.rs), which can
name the import a use binds to. Put the resolved declaration and the
evidence for reaching it in the package report. A single-file query's
relationship summaries, direct recursion, and lint rules keep their
existing meaning. Bump the `hug refs` report version for the expanded
`files` and resolved rows. The boundary notice describes the scope and
the language support, including on empty reports.

**First pass:**

| Language | Resolved | Reported as limited |
|---|---|---|
| Rust | the crate's module tree (`mod`, `foo.rs`, `foo/mod.rs`, `#[path]`), `crate::`/`self::`/`super::` paths, `pub use` chains, **glob imports** (followed to a fixed point), type-qualified paths through a package-wide index of `impl` members (`Type::f`, `Self::f`, `Enum::Variant`), `self.f()` to a method of the enclosing type, paths written inside macro invocations | member uses whose receiver type is not written (see [Member access](#member-access)), items generated by macros and derives (`X::default()`), associated items of generic parameters, other crates |
| TypeScript, JavaScript | relative specifiers with extension and `index` probing, `tsconfig.json` `baseUrl`/`paths`, the package's own `exports`, barrel re-exports, `require()` with a literal | dynamic `import()`, computed specifiers, other packages |
| Python | relative imports, absolute imports rooted at the package (`pyproject.toml`, `src/` layout, `__init__.py`) | `from x import *` without a literal `__all__`, `importlib`, path manipulation |

Python also needs the local binding rules that prove a use refers to a
particular import, including aliases and shadowing. Until those rules can
establish a binding, the report gives a limitation for the use. For Rust,
identify crate roots within the package and keep their module namespaces
distinct. Where target selection or conditional declarations make a
binding ambiguous, give a limitation. For TypeScript and JavaScript,
interpret module paths and configuration within the package boundary.
Unsupported configuration or resolution outside it yields limited coverage.

**Second pass:** the remaining supported programming languages (Go, Java,
C#, C, C++, Swift, Scala, PHP, Perl, Lua, Bash, Zsh) are part of this
feature, as Phase 6. Each one's loading and dispatch rules differ, so
before the second pass is planned, publish a support table per language in
the form of the first-pass table: the import, forwarding and member forms
its resolver proves, and the forms it reports as limited. A language is
done when the fixtures for its table pass. Until a language has a resolver,
its supported occurrence queries and file-local evidence still apply;
cross-file results there are name-only suggestions where evidence exists,
with an explicit limitation naming the missing resolution or capture
coverage.

Whatever a resolver cannot prove degrades to `name_only` with a coverage
reason; it never guesses. When a path matches several trait impls of one
type (`from`, `try_from`), every match is a candidate and the edge is
`name_only`.

Glob imports are required for Rust because they carried more cross-file
edges than named imports in one of the measured crates. Resolve explicit
names and glob propagation using the package's current declarations. Follow
each cycle until the set of visible candidates stops growing. Keep
ambiguities, apply lexical shadowing, visibility, and namespace rules, and
require a unique binding before emitting a proven edge. Share the
`tree-hugger` library's existing [re-export evidence](../../docs/reexports.md)
where it proves forwarding. Preserve its distinction between definite and
conditional forwarding. Fix two Rust import record defects needed for
resolution. `use super::super::*;` must produce an import record and
`use super::*;` must retain the glob and module path.

## One store: the Tree Hugger database

Today's cache stores one JSON entry per file path under the system temporary
directory. SQLite lets commands retrieve only the data they need and share
analysis of identical source across checkouts. In the [measurements](#spike-findings),
decoding was about two-thirds of the CPU cost of a warm run, locals were
68% of stored records, and rebuilding record IDs took 6 ms for all the
sampled records. Index tables let the report look up names across files.

The JSON cache and its code are removed; nothing migrates, because every
entry can be recomputed.

```mermaid
flowchart LR
    D["Read current file bytes"] --> K["Compute analysis key from bytes and extraction inputs"]
    B["Read base bytes from Git"] --> K
    K --> A["Read or compute the needed analysis sections"]
    A --> C["Compare base and current declarations"]
    C --> Q{"Search for dependents?"}
    Q -->|Yes| I["Search the verified current package using the name index"]
    Q -->|No| R["Write the report"]
    I --> R
```

### Analysis is addressed by content

An analysis key includes the source content hash, language, grammar,
extractor version, and inputs that change extracted facts. Keep the public
record schema and the storage format versions distinct. Use `biscuit-hash`
for content keys and section checksums.

- Include explicit path-dependent extraction facts, such as the test-file
  classification and whether a JavaScript or TypeScript extension marks a
  module. Preserve analyzer fingerprints and option distinctions where
  they affect results, including experimental diagnostics and any exposed
  forced-language provenance. Compute historical inputs from the pinned
  base tree. A file move or second checkout can reuse an entry when the
  bytes and extraction inputs agree.
- Store references to records in the same file using path-free keys.
  Rebuild paths, IDs, and linked IDs together on read, including relationship
  targets, evidence owners and candidates, then apply the normal display
  projection. Keep the absolute current source identity contract. Base
  records use the historical path without following today's aliases and
  carry the base side explicitly in reports. A literal import or path
  written in source is evidence and stays as written.
- Keep resolved package relationships out of content-addressed analysis.
  The same bytes can bind differently after a rename or a change to
  `Cargo.toml`, `tsconfig.json`, or another file. Compute those bindings
  from the run's captured inventory and relevant local configuration.

### Sections, not one entry

An analysis is stored as independent **sections**, one row each, and a
command reads only the sections it needs:

| Section | Read by |
|---|---|
| items and members | every declaration command |
| locals | `--scope local`, `--all-scopes`, `functions`/`types` nested declarations, references |
| imports and exports | `imports`, re-exports, import resolution |
| occurrences and reference coverage | `refs`, `blast-radius` |
| documentation and metrics | selectors and outputs that ask for them |
| comparison fingerprints and attributed ranges | `--changed`, `blast-radius` |
| diagnostics | `lint` |

- The analysis planner still decides which capabilities and declaration
  kinds a query needs. A section must say exactly what it covers, using a
  distinct representation for missing data and computed-empty data. For
  example, a functions-only result cannot satisfy a later request for all
  items, and documentation coverage does not imply metrics coverage.
  Widen the affected section when needed and project wider results back to
  the precise request. Reuse the existing
  [coverage projection](../../lib/src/analysis/coverage.rs) in `tree-hugger`
  to preserve the behavior of narrow queries. Ordinary declaration scans
  still avoid occurrence and comparison work.
- Each section is encoded with `postcard` (a compact positional format
  with a documented, stable wire format) over dedicated storage types,
  decoded into owned values, compressed, and stored with a checksum of its
  bytes. A zero-copy format was considered and rejected: its measured floor
  is 15 ms better over this whole repository, every consumer needs owned
  public records anyway, and archived types would spread through the read
  path. The public record types are not used for storage: their serde
  attributes (omitted empty fields, tagged enums) only round-trip in
  self-describing formats, and per-record constants (schema version,
  provenance, language) belong once per section.
- Refuse and recompute sections with invalid checksums, versions, decoding,
  or data. Carry forward validation of coverage, source spans, record
  identity, and consistency between related sections, including reference
  evidence. A missing index projection is a miss too. Rebuild it with the
  section it describes before using it to exclude candidate files.

### Paths, packages and the cross-file index

- `file` records an observed current path, its analysis key, and its scope.
  `package` records each scope root and its last use. Base reads can share
  analysis rows but cannot change a current path's mapping.
- **Index tables**, keyed by content key and written with the sections they
  derive from: declared names (kind, name, key within the file), imports
  (source as written, imported name), exports, `impl` members by type name,
  and the distinct names a file uses. "Which files use this name?" joins
  the normalized name to analysis keys, then to the current run's verified
  package inventory. Load occurrence detail only for the matching files.

Before searching for dependents, discover the full eligible package, read
each file once, and compute its analysis key using the same bytes the
analysis will consume. Populate missing name and declaration index data as
needed, even on a cold or partially populated database. Use those exact
path-to-key pairs for every lookup in the report. Previously seen `file`
rows can help maintain the store but cannot contribute results without
verification in the current run. An edited file may introduce the first
use of a name, and a deleted file must disappear from the report.

> **Reader's note.** A content key makes cached analysis reusable. It
> cannot tell which files exist or which bytes are current. Verifying the
> package inventory up front makes cold, warm, and concurrent runs agree
> for the same captured inputs. With `--no-cache` or an unavailable store,
> build the same query inputs in memory. Commands that only select files
> or compare declarations skip this package-wide work.

Storing every record as its own row was measured and rejected: twice as slow
to read, many times slower to write, and three times the size.

### Rules

- **Location.** Use `.tree-hugger.db` under the user's home directory,
  obtained through `biscuit-file`. `TREE_HUGGER_DB` selects a different
  path and lets tests isolate the store. Use `rusqlite` with `bundled`,
  following `biscuit-icon`, `dmls`, and `claudine`.
- **Cache equivalence.** Database-backed and uncached analyses produce the
  same source reports. `tree-hugger` keeps its library cache entry point
  for optional reuse and changes the storage behind it.
  [SymbolCache](../../lib/src/cache/symbol_cache.rs)
- **Reads and writes.** Batch section reads in short transactions on one
  reader connection and decode on workers. Parallel reader connections did
  not improve the sampled scan. Workers encode and compress analyses and a
  single writer per process batches updates. Publish a section and its
  derived index rows together. When writes overlap, merge coverage or
  retain the wider valid section. An interrupted or narrower write must
  never expose a partial or downgraded result.
- **Collection.** When a complete package inventory succeeds, reconcile
  its path mappings with the observed files. At most once a day, prune
  missing roots and roots unused for 30 days, then remove analyses and
  their index rows that have no current file reference and have not been
  read for 30 days. Refresh recent-use data in batches, including reads of
  base blobs. Transactional checks protect references added by other
  processes. Treat inaccessible roots as unknown rather than deleted.
- **Fallback.** If the database is corrupt, unreadable, or locked past a
  short timeout, continue with the in-memory path and explain the fallback
  under `--verbose`. Refuse unknown database layouts and leave their files
  in place so different installed versions cannot reset one another.
  Recompute bad sections in a known layout when writable.
- **Concurrency.** Use SQLite write-ahead logging on supported local
  storage so concurrent invocations can read while writes are committed.
  SQLite coordinates writers across processes. Keep the same fallback on a
  location that cannot support the required locking.
- The index's export rows hold item and member exports only. Today the
  complete index also lists the locals of an exported function as exports
  (`let local` inside `pub fn run`); that is a defect, fixed in this feature.
- `hug cache path` prints the configured path without opening the store.
  `hug cache clear` clears the recognized store in a write transaction.
  It succeeds on an absent store and reports an explicit error for a
  locked, corrupt, or unknown store. It does not unlink an open database.
  A later scan, including one already in progress, can repopulate it.
  `hug cache dump <file>` reads the matching stored analysis for that
  file's current bytes and prints its available sections as JSON. Report
  an explicit miss or read failure without starting a scan. To recover a
  corrupt store or switch between incompatible layouts, select a new
  path with `TREE_HUGGER_DB`.

## `hug blast-radius`

```text
$ hug blast-radius --base default
Base: origin/main at 3f9c2ab (merge base with HEAD)
Scope: package tree-hugger; references from other packages are not searched.

Modified (signature)
  public function parse(text: &str, strict: bool) -> usize  src/parse.rs:12:1
    established
      - src/parse.rs#run 30:1 — Call parse 34:17
    resolved
      - src/cli.rs#main 8:1 — Call parse 15:9

Removed
  public function legacy_parse  src/parse.rs (base 40:1)
    resolved (dangling)
      - src/compat.rs#shim 4:1 — Call legacy_parse 6:5

Modified (body)
  private method norm(self) -> f64 [in type Point]  src/shapes.rs:6:5
    name_only
      - src/draw.rs#render 20:1 — Call p.norm 24:14

Modified (body)
  public method new() -> Parser [in type Parser]  src/parse.rs:50:5
    name_only: 412 occurrences in 37 files (list with --include name-only)
```

Use normal file and declaration filters to select changes. Match a removed
symbol against its base path and record. Match an added or modified symbol
against its current path and record. A file-level entry matches file filters
on either of its paths and is omitted when a declaration selector applies.

| Option | Behavior |
|---|---|
| `--change added\|removed\|modified` | Select a symbol change type. Omit file-level entries while this filter is active. |
| `--class signature\|body\|docs\|formatting` | Select any matching class on a modified symbol. `formatting` requires `--include formatting-changes`. |
| `--include formatting-changes` | Include formatting-only edits. |
| `--include name-only` | List name-only dependents above the five-file threshold. |
| `--no-dependents` | Report changes only. |
| `--depth N` | Use a positive integer. An explicit depth and `--include name-only` each conflict with `--no-dependents` and `--count`. |

`--include` may be repeated. An invocation selects one output mode out of
the default listing, `--json`, `--jsonl`, and `--count`. `--plain` and
`--verbose` retain their usual roles. `--json-full` is for declaration
indexes and gives an argument error here. Render the listing with
`biscuit-terminal` components.

The library returns structured data containing the resolved base, scope,
changes, evidence, limitations and file errors. Callers supply the starting
directory, base, selection options, dependency depth, and cache policy. The
library returns a request failure for a Git error and returns usable changes
alongside file errors when some sources cannot be analyzed. The CLI maps
this result to output and exit status.

| Output | Contract |
|---|---|
| `--json` | A versioned envelope with `report_schema_version`, `schema_version`, `root_dir`, `base`, `scope`, `changes`, coverage information and `errors` last. An empty comparison writes `changes: []`. |
| `--jsonl` | One self-contained JSON object per selected change, with versions, base, scope and root. A valid empty comparison writes no lines. File errors go to stderr. |
| `--count` | One number followed by a newline, counting selected change entries, including file-level entries when selected. |

A symbol change carries the current record for additions and modifications,
the base record for removals, plus explicit base and current sides (path,
ID and span where present). A symbol can have a different ID on each side
even at the same path. File-level changes carry paths and affected ranges.
Dependent entries identify the current owner or ownerless region, tier,
distance, and available evidence sites. Always return name-only counts when
dependents were searched. Report whether the search ran so a skipped search
can be distinguished from an empty result. Use the existing relative path
projection with `/` separators, with the report's root stated explicitly.
Order changes by reported path and source position, and dependents by
distance, tier, path and source position, with stable tie breakers. Identical
inputs produce the same report across cache states and worker counts.

Exit `0` for a successful comparison, including an empty one. Exit `1`
for Git, file, or output failures. A Git error produces no report, while
file errors retain the available results. Exit `2` for invalid arguments.

## Phases

1. **Base resolution (sniff).** Add upstream and default-branch merge-base
   forms. Introduce `--changed-files` with the existing file selection
   behavior and the shared base forms. Keep `--changed` as a file-level
   spelling until the symbol filter is ready in Phase 3.
2. **The database.** The content-addressed, sectioned SQLite store replaces
   the per-file JSON cache for every existing command, with the cache
   contract and its tests carried over; path-free stored records; `hug
   cache`.
3. **Changed symbols (library).** Historical source input, comparison
   fingerprints, matching, classes, and attribution. Extend variant and
   field spans, move changed-file ownership checks into the library, and
   use the result for the new declaration-level `--changed` selector.
4. **`hug blast-radius` without import resolution.** The command, its output
   modes, `established` same-file dependents and `name_only` cross-file
   dependents from the index tables.
5. **Resolution, first pass.** Rust, TypeScript/JavaScript, Python: import
   resolution, field-use occurrences and member access from declared types;
   `resolved` and `dangling` dependents within the approved removal scope,
   `--depth`, and adoption by `hug refs`.
6. **Resolution, second pass.** Publish a support table for each remaining
   language, then apply the same evidence rules to the forms in its table.

Phases 1 and 2 are independent and may run in parallel. Each phase is usable
on its own and lands with its docs.

## Spike findings

Five throwaway measurements were made against this repository on 2026-11-26.
The prototype code was discarded. The measurements inform the design and
do not set acceptance thresholds.

### Symbol matching over real history

The last 400 non-merge commits that modified Rust files (6,216 file pairs)
were replayed: `hug` analyzed the parent and the commit version of each
file, and a comment- and whitespace-free token fingerprint was compared per
declaration.

| Measure | Result |
|---|---|
| Declarations `--changed` would list for those files | 498,247 |
| Declarations actually modified or added | 28,558 (about 6%) |
| Modified, matched by kind + qualified name + ordinal | 13,875 |
| of which false, caused by ordinal renumbering | 2 (one file, `impl From<..>` inserted) |
| False with the implemented trait added to the key | 0 |
| Modified whose header changed (`signature` class) | 1,721 (12%) |
| Matched declarations that differ only in comments or whitespace | 279 (2% of modified) |
| Containers counted as modified only because a member changed | 527 (4%) |
| Declarations sharing kind and qualified name with another | 1,946; 818 once the trait is in the key |

- Symbol-level reporting is worth building: it cuts the file-level list by
  about 17 times.
- Ordinal renumbering is real but rare. The trait in the key removes every
  observed case and more than halves the groups that rely on an ordinal; the
  remaining groups are mostly `#[cfg]` twins and impls that differ only in
  the self type, which the fingerprint-first pairing in
  [Matching](#matching) covers.
- Cosmetic-only edits are uncommon, so ignoring them hides little.
- The innermost-declaration rule matters: without it one in 25 reported
  modifications is a module or type that merely contains the real change.

Limits: Rust only, a lexical tokenizer standing in for syntax leaves, and
"false" detected only where an identical declaration existed on the other
side. Enum variants and fields never registered as modified, because their
recorded span is the name alone (see [Attribution](#attribution)).

### JSON files versus SQLite

A cache was populated by `hug symbols` over the whole repository (6,569
files, 254,816 declarations) and its entries were loaded into three stores.
Times are for all entries, warm page cache, 32 threads.

| Store | Read and parse | Write | Size |
|---|---|---|---|
| JSON files (today) | 1.27 s | 0.06 s | 1,349 MB |
| SQLite, one blob per file | 1.7–2.1 s | 4.2 s | 1,362 MB |
| SQLite, one zstd blob per file | 1.1–1.2 s | 0.4 s | 131 MB |
| SQLite, one row per record | 2.2–2.4 s | 28.3 s | 3,869 MB |

For reference, `hug symbols --count` over the same files takes 5.0 s cold
and 1.2 s warm today.

- One compressed blob per file took about as long to read and parse as
  the JSON cache and used about one-tenth of its disk space. Storing each
  declaration in a separate row took longer to read and write.
- An indexed name lookup takes about 6 µs, so narrow index tables answer the
  cross-file question cheaply.
- These times parsed entries into generic JSON values, which is far slower
  than Tree Hugger's own typed decoding. They rank the stores correctly but
  overstate decoding. [Encoding, sections and store overhead](#encoding-sections-and-store-overhead)
  reports the typed decoding measurements.

Limits: one Linux host with the cache on `tmpfs`; no concurrent writers.
Windows and WSL2 file-locking behavior was not measured.

### Encoding, sections and store overhead

The same 6,569 entries (788,244 records, 68% of them locals) were decoded
into Tree Hugger's real record type. Times are for all entries on 32
threads; "items and members" leaves the locals out.

| Decoding | All records | Items and members only |
|---|---|---|
| JSON (today) | 285 ms | 88 ms |
| MessagePack with field names | 116 ms | 52 ms |
| Floor for any owning decoder (cloning the decoded records) | 53 ms | 23 ms |
| Floor for a zero-copy format (decompress and checksum only) | 38 ms | 14 ms |

- On one thread JSON decoding takes 3.8 s, against the 5.6 s of CPU a warm
  `hug symbols --count` uses in total: about two-thirds of a warm run.
- Splitting locals into their own section cuts decoding 3.2 times for the
  common commands before any change of encoding; a compact binary encoding
  on top is worth another 2 to 4 times.
- A positional binary format does not round-trip through the public record
  types' existing serde attributes, so storage needs its own types.
- The repeated file path makes up 17% of the JSON bytes. Recomputing IDs
  from paths took 6 ms for all 788,244 records.
- Reading and hashing every source file takes 8 ms; it is not worth a
  modification-time shortcut.

Raw read overhead for the 6,569 compressed blobs (118 MB), no decoding:

| Store | Time |
|---|---|
| Files | 6 ms |
| SQLite, parallel connections | 54–107 ms depending on page size |
| SQLite, one connection in one transaction | 66–77 ms |
| redb (embedded key-value store) | 1–4 ms, lookups only |

- SQLite costs roughly 0.1 s per full scan of this repository and does not
  improve with more connections. That is accepted: redb allows one process
  at a time, and concurrent `hug` runs are a requirement.

Rust field uses over 5,950 files (for [Member access](#member-access)):

| Form | Count | Provable from a written type |
|---|---|---|
| Field read or write `x.f` | 128,570 | 64,750 |
| of which receiver is `self` or a `self` chain | 30,105 | yes |
| of which receiver is a typed parameter | 26,742 | yes |
| of which receiver is a local with a declared type or a literal/constructor initializer | 7,903 | yes |
| of which receiver is an untyped local, closure parameter, pattern binding or other expression | 63,820 | no |
| Struct-literal field initializer | 139,689 | yes |
| Struct-pattern field | 12,323 | yes |
| **All field uses** | **280,582** | **216,762 (77%)** |

For scale, the repository has 3.7 million occurrences today and 532,987
method calls through a receiver.

Limits: one Linux host; the binary rows are a named-field format and two
floors, not the format that will be built; "provable" was classified by
syntax and assumes the written type then resolves, and it counts a
constructor initializer as provable without checking its return type; Rust
only.

### Name-only noise and index size

Run by a subagent over the same 400 commits: 9,016 distinct modified symbols
that still exist, each checked against the current checkout of its package
(nearest `Cargo.toml`), using the occurrences `hug --json-full` reports for
6,569 files.

Same-name occurrences in other files of the package were 23% bound to a
local declaration (ruled out), 2.5% bound to an import, and 74% unbound.
The unbound candidates per changed symbol are shown below. `p90` and
`p99` are the 90th and 99th percentiles.

| Group | Symbols | Files: median / p90 / p99 / max | With no candidates | With more than 100 occurrences |
|---|---|---|---|---|
| all | 9,016 | 0 / 7 / 300 / 785 | 59% | 5% |
| function | 5,270 | 0 / 1 / 40 / 588 | 82% | 2% |
| method | 1,738 | 2 / 85 / 784 / 785 | 30% | 20% |
| type-like | 1,728 | 1 / 2 / 19 / 86 | 19% | 1% |
| name declared once in the repository | 6,156 | 0 / 1 / 7 / 78 | 74% | 0.3% |
| name declared more than 50 times | 915 | 16 / 269 / 784 / 785 | 18% | 41% |

- The noise is concentrated in methods and common names (`new`, `clone`,
  `join`, `push`, `get`), with a long tail; most symbols have few or no
  candidates. Hence a count above a small threshold and a list below it.
- Only 2.5% of candidates were already bound to an import. That figure
  omits paths and globs that the package resolver may establish. Much of
  the tail is receiver calls, where the written type often provides too
  little evidence. See [How much import resolution proves in Rust](#how-much-import-resolution-proves-in-rust).
- A few distinctive types (`CompositionError`, `ComposeOptions`) also have
  hundreds of unbound uses, likely through glob imports and variant paths,
  so the tier cannot simply be hidden.
- A textual filter (the file imports the name, its container, or its module)
  cut candidate files at p99 from 301 to 32, but its recall was not
  measured, so it may order candidates and must not drop them.

Index tables built in SQLite for the whole repository:

| Table | Rows |
|---|---|
| declarations (items and members) | 254,816 |
| imports | 82,313 |
| exports (items and members) | 27,998 |
| distinct names used per file | 710,978 (from 3.7 M occurrences) |

- 70 MB with the per-file indexes that freshness needs (replacing one
  file's rows: 0.5 ms with them, 34 ms without), built in 4 s. About 10 KB
  per source file, beside the 131 MB of compressed entries: roughly 200 MB
  per checkout.
- "Files in package P that use name N" takes a median of 7 µs (p99 145 µs).
- Size alone does not call for a cap, but rows of deleted checkouts are
  never revisited, which is why the database has a collection rule.

Limits: Rust symbols only; candidates were counted, not true dependents, so
there is no false-positive rate; variants and fields are absent (name-only
spans); the package was taken from the current checkout, not from each
commit's tree; the tables were built in Python on one Linux host with no
concurrent writers; the per-checkout total is a linear extrapolation.

### How much import resolution proves in Rust

Run by a subagent: a 560-line Python resolver over `hug --json-full` output
for `tree-hugger/lib` and `darkmatter/lib` (562 files, 322,000 lines),
classifying every occurrence.

Share of each declaration kind's cross-file uses that resolution proves:

| Declaration | tree-hugger: named imports and paths only | tree-hugger: with globs | darkmatter: named imports and paths only | darkmatter: with globs |
|---|---|---|---|---|
| Free functions | 49% | 99.7% | 78% | 97% |
| Types | 18% | 99.9% | 69% | 99% |
| Associated functions (`Type::f()`) | 24% | 67% | 47% | 81% |
| Enum variants | 13% | 83% | 54% | 77% |
| Constants and statics | 78% | 97% | 63% | 89% |
| Methods (`x.f()`) | 0.0% | 0.1% | 0.1% | 0.1% |

- **Glob imports had to move from "limited" to "resolved".** Without them
  the headline tier misses most uses of types in one crate; with them it is
  near complete for everything except methods.
- **Type-qualified paths are worth an impl-member index**: 2,506 cross-file
  call edges in darkmatter, with no inference involved.
- **Paths inside macro invocations** lift enum variants further (to 98–99%).
- **Most receiver calls remain unproven.** Calls of the form `x.f()` make
  up 59–71% of all calls. Using the type of `self` resolves 99% of
  `self.f()` calls, almost all within the same file. Using written
  parameter, `let`, and field types would add 1,764 edges in
  darkmatter against 35,621 name-only method candidates: 54% of receivers
  are call chains or expressions and 27% are unannotated `let`s.
- All 64 resolved edges read against the source were correct. Of 18
  name-only method candidates on names unique in the crate, 14 really called
  that method.
- The prototype's resolution core is about 300 lines; the estimate for the
  real Rust resolver is 1,500–2,500 lines plus tests, with the glob fixed
  point (cycles between `use super::*` and `pub use child::*`) the main
  design risk.

A later comparison with the repository's GitNexus call graph (indexed from
the main checkout) covered cross-file calls inside `tree-hugger/lib`, as
caller file, callee file and callee name:

| | Pairs |
|---|---|
| Found by both | 220 |
| Prototype only | 267 |
| GitNexus only | 179 |

- The prototype-only pairs are mostly reached through glob imports
  (`use super::*`), which GitNexus does not follow.
- Of the GitNexus-only pairs, 107 are receiver method calls that the
  prototype leaves `name_only`. GitNexus binds them by name when the file
  imports something from the declaring file. Some are right
  (`binding_count`, `add_dynamic`); some are wrong (`root_node` and `node`
  bound to Tree Hugger types when the call is on a tree-sitter value).
- The comparison shows why glob imports matter and why an import from a
  declaring file is insufficient evidence to bind a receiver call. That
  signal can order `name_only` candidates.

Limits: two crates by one author; no compiler or language-server ground
truth;
the method figures are upper bounds on candidates, not counts of true calls;
visibility, `#[cfg]`, items declared inside function bodies, macro-generated
items, trait default methods and type aliases were not modeled; field
reads are not occurrences, so field dependents were not measured.

## Acceptance and verification

- **Git and selection.** Use scratch repositories for all four base forms.
  Upstream and default ignore commits unique to the other branch. Cover an
  unborn `HEAD`, a missing upstream or default ref, a linked worktree, an
  exact move, an edited move, a staged edit restored on disk, and a Git
  failure that leaves stdout empty. Preserve existing changed-file tests
  under `--changed-files`, including ownership and ignore rules. Verify
  that file-only selection performs zero historical source reads.
- **Change attribution.** A method edit reports the method alone. Inserting
  a same-named method in a second trait implementation or adding a
  conditional function twin reports one addition. A field type or variant
  payload change is a member signature change. Check combined
  signature/body/docs edits, doc-only edits, ordinary comments, significant
  indentation or literal changes, and `--include formatting-changes` with
  no dependents. A recovered parse error reports a file error without
  creating additions or removals from the recovered tree.
- **Command and output.** `hug functions --changed` lists the selected new
  and modified functions, including nested functions. Check explicit local
  scope selection. `classes` retains parent context without counting it.
  `--changed` conflicts with `--json-full` and `--prelude`.
  `--changed-files --json-full` still emits complete indexes. Check the
  structured output, order, empty results, partial errors, and argument
  conflicts for `hug blast-radius`. Through the existing real-terminal
  tests, verify the styled listing on each configured backend using
  focus-safe spawns.
- **Reference evidence.** In each first-pass language, fixtures prove a
  direct import, an alias or re-export, local shadowing, and a dangling use
  from the approved scope. Include a surviving replacement that rules out
  a dangling match. `hug refs` reports a proven cross-file caller and
  identifies its target in `--callees`. In Rust, include cyclic globs,
  `Type::f` with a separate implementation file, a path inside a macro,
  and typed field reads, literals and patterns. An unsupported receiver
  remains name-only with a reason. Check five-file and six-file thresholds,
  nested-package exclusion, a test caller outside a seed's file filter, and
  dependency depth through a cycle with two paths to the same owner.
- **Store correctness.** Compare database-backed reports with `--no-cache`
  where the database is cold, warm, locked, corrupt, or from another
  schema version. An unreadable database cannot drop results and an
  unknown version is left intact. An edited or newly added caller appears
  immediately, and old paths vanish after deletion or rename. A changed
  package configuration can change resolution even when source bytes are
  unchanged. Concurrent partial writes preserve correct coverage.
- **Reuse and maintenance.** Two checkouts share analyses for identical
  inputs and each receives its own paths and linked IDs. A declaration-only
  command reads no occurrence sections. Narrow and widened requests agree
  with fresh analysis. A damaged section or missing projection is rebuilt.
  Port the existing cache correctness and version-rejection cases to SQLite.
  Check collection with controlled timestamps, including recently used
  base analyses and live packages. Verify the old JSON store is untouched.

Add these cases to the hermetic suites for Git, analysis, and SQLite and to
the real-terminal suite for rendering. Use the repository's normal Linux,
macOS, native Windows, and WSL2 checks to verify database paths and locking.
Use the existing measurements to justify the storage and resolver choices.

## Documentation required with implementation

- A new `docs/blast-radius.md` topic page (what a changed symbol is, the
  tiers, a diagram of the run), and the command in `docs/cli.md`.
- `docs/cache-design.md` and its detail pages, rewritten for the database:
  location, rows, freshness, damaged rows, `hug cache`.
- Update `docs/references.md` and its detail pages to describe both the
  file-local library evidence and the package search in `hug refs`.
  Document language limits and the JSON report version change.
- Update `docs/symbol-reports/changed-files.md` and the JSON report guide
  with the new selector, metadata, `--changed-files`, and base forms.
  Update the library and record docs for historical inputs and member spans.
- Update the root and area dependency docs for any added dependencies,
  including SQLite, the section encoding and compression, and the library's
  use of `sniff`. Update Sniff's Git API docs for the new base forms.
- Update the overview READMEs and the `tree-hugger` and `sniff` repo skills
  where their described workflows change. Update and publish caller skills
  if the affected areas provide them.

## Open Questions

### How far should the report trace a removed symbol's import path?

A caller may still use `read` through an alias after the declaration, its
file, or a forwarding file disappears. A failed current import proves
something is missing, but can have several possible historical targets.
This decision determines when the report can name the removed declaration
as the cause and how much of the base package it must analyze.

1. **Prove a missing declaration through a surviving module (recommended).**
   Mark a use `dangling` when the current import or written path still
   reaches a unique module, the current lookup has no binding, and the
   corresponding base module uniquely supplied the removed declaration.
   Follow aliases while the route can still be established. If the route
   itself disappeared, report limited coverage. **Pros.** Gives direct,
   actionable evidence using the current inventory and targeted base reads.
   **Cons.** Can miss real breakages after deleting or moving an entire
   file or removing an intermediary re-export. Recommend this for the
   first release because it gives a concrete guarantee without requiring a
   second package-wide resolver run for every comparison with removals.
2. **Resolve surviving callers against both package trees.** Reconstruct
   the base package's modules, configuration, and re-exports. For each
   surviving use, require a unique old binding and a demonstrably missing
   current binding. **Pros.** Can prove breakage across removed files,
   moved modules, and vanished forwarding chains. **Cons.** Adds historical
   package discovery and analysis. It must also establish when an edited
   or newly added caller can meaningfully be compared with the old tree.

> **Author's note.** The drafting position favors option 2. Deleting or
> moving a whole file is the most common way a symbol is removed, and it is
> exactly the case option 1 reports as limited coverage. The base side's
> analyses are addressed by content, so most are already stored; the added
> work is listing the base tree's package and running the resolver over it.
> A caller that is new or edited is still well defined against the base
> tree: its written path is looked up from its module's position there, and
> a module that did not exist in the base gives no dangling result.
