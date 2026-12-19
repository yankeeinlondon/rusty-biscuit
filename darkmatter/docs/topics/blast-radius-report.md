# The Repository Blast-Radius Report

A blast-radius report answers "what can this change affect?" for a whole
Git checkout: which files and declarations changed against a base, which
tests to run, which documents may need an edit, and how much of the
repository was actually searched. This page describes the report's data
shape (version 1), which the Darkmatter library defines in
`darkmatter::blast_radius`, and `darkmatter::blast_radius::blast_radius()`
produces it. The `blast_radius()` expression function returns it to a
composed document (see [In a document](#in-a-document)), and
`claudine blast-radius --json` prints it (see
[Blast Radius](claudine/docs/topics/blast-radius.md) for the command, its
human view, and test selection against a build).

## Getting a report

A report is produced by a provider for one request. `blast_radius()` uses
the in-process provider:

```rust
use darkmatter::blast_radius::{BlastRadiusOptions, BlastRadiusRequest, blast_radius};

let request = BlastRadiusRequest {
    checkout: checkout_root,              // the admitted checkout
    relative_roots_from: launch_directory, // where `./docs` resolves from
    options: BlastRadiusOptions::default(),
};
let report = blast_radius(&request)?;
println!("{}", serde_json::to_string(&report)?);
```

- `BlastRadiusOptions::default()` compares against `default` (the point the
  branch left the default branch), follows references 2 steps, and scans the
  default document roots. `document_roots: Some(vec![])` scans no documents.
- A provider implements `BlastRadiusProvider` and returns the whole report,
  coverage included. `blast_radius_with` returns the provider's report in
  report order (see [Ordering](#ordering)), so two providers holding the same
  facts serialize the same bytes.
- The in-process provider, `InProcessProvider`, finds the Git checkout that
  contains `checkout` and its packages with Sniff, then lets Tree Hugger
  compare it against the base and search it (see
  `tree-hugger/docs/repository-facts.md`). `blast_radius()` uses it with
  Tree Hugger's configured cache (`TREE_HUGGER_DB`, else
  `~/.tree-hugger.db`); when that cache cannot be located, the analysis
  runs uncached, which searches exactly as much.
  `InProcessProvider::uncached()` never opens a cache; pass it to
  `blast_radius_with`. The provider admits every local read unless it is
  given the caller's read policy with `with_observer`; the
  `blast_radius()` expression passes the composing document's policy, so a
  refused read is never opened and is reported as `read_denied` coverage. A test that reads an unchanged Markdown file whose static
  `::file` chain reaches a changed file is found through that chain (its
  witness kind is `transclusion`).
- When no report can be produced, the error says why, with a registered code:
  `blast-radius/no-checkout`, `blast-radius/invalid-base`,
  `blast-radius/git-observation-failed`, or
  `blast-radius/invalid-document-root`. Each carries a snake_case `reason`
  token, such as `unresolved_reference` for a base that names no local
  commit. Each code is a registered user event (see
  `darkmatter/docs/errors/user-events.md`).

  | `invalid-base` reason | When |
  | --- | --- |
  | `unresolved_reference`, `non_commit_reference` | the ref names nothing, or a tree or blob |
  | `no_upstream`, `detached_head`, `unborn_head` | `upstream` or `default` needs a branch or a commit `HEAD` does not have |
  | `missing_base_ref`, `base_ref_not_symbolic` | the tracking ref or `refs/remotes/origin/HEAD` is missing, or names no branch |
  | `no_merge_base`, `incomplete_history`, `multiple_merge_bases` | no single merge base: unrelated histories, a shallow clone, or a criss-cross merge |

  `git-observation-failed` carries `bare_repository`, `merge_conflicts`,
  `base_object_unreadable`, `ownership_unverifiable`, or `backend`.

## In a document

A composed document can ask for the report, or for the current declarations
of its own checkout, with four expression functions. Each answers for the
Git checkout that contains the document itself, so a note transcluded from
another checkout (`::file ~/notes/review.md`) reports on that checkout, not
the one the command was run in.

```markdown
---
report: "{{ blast_radius({base: 'head', document_roots: []}) }}"
---

{{ length(report.changes) }} files changed since `HEAD`.
The entry point is defined in {{ find_symbol('src/**#main').path }}.
```

| Call | Returns |
| --- | --- |
| `blast_radius(options?)` | the version 1 report described on this page |
| `get_symbols(query)` | every matching declaration (`symbol-record[]`), `[]` when none |
| `find_symbol(query)` | the first record `get_symbols(query)` would return, or `null` |
| `get_public_symbols()` | the names a `blast-radius` frontmatter entry can use for the document's package |

**`blast_radius()` options.** `options` is optional, and `blast_radius()`
and `blast_radius({})` are the same call. It accepts only `base` (a nonempty
string: `default`, `head`, `upstream`, or a local ref or commit), `depth` (a
whole number of at least 1), and `document_roots` (a list of nonempty
strings; `[]` scans no documents). Any other key, a written `null`, or a
value of the wrong type fails the call with an ordinary argument error. An
explicit relative root (`./docs`) starts at the document's directory.

The report compares the working tree with Git history, so it is made only
when a document is really composed. A dry run (`md compose --dry-run`)
leaves the expression as written and records why; validation and the editor
never run it; and a schema `{{ … }}` slot may not call it.

**Symbol queries.** A query is a case-sensitive glob over qualified names,
written one of three ways:

| Query | Searches |
| --- | --- |
| `"*Event"` | the document's package; outside a package, its package area; outside both, nothing (`[]`) |
| `"src/**#*Event"` | the files the path glob before `#` selects, from the checkout root (`./` starts at the document's directory) |
| `{name: "*Event"}` | the same as the plain string |

Each record has the declaration's `name`, `qualified_name`, `kind`, its
repository-relative `path`, and its one-based `span`; records are ordered by
qualified name, path, kind, then span:

```json
{ "name": "UserEvent", "qualified_name": "UserEvent", "kind": "struct",
  "path": "darkmatter/lib/src/user_events/event.rs",
  "span": { "line": 12, "column": 1, "end_line": 40, "end_column": 2 } }
```

`get_public_symbols()` lists the exported, non-test declarations of the
document's package (else its area), each spelled as the shortest name suffix
that names it alone, in its package and in its area: functions first, then
structs and classes, then enums, then the rest, each group in spelling
order, at most 5,000 names. A name that a declaration in a module's own file
may also answer to is not offered: where `Event::run` is always safe,
`api::run` is left out if the area has both a `mod api;` and a file-level
`run` elsewhere, because an entry spelling it could be ambiguous (see
[Modules](#modules-and-their-files)). Raw names come without `r#`.

**How current an answer is.** Tree Hugger's symbol cache (`TREE_HUGGER_DB`,
else `~/.tree-hugger.db`, taken from the request's captured environment and
home) keeps an **index** of each package, area, or path glob that was
searched: which source files it had and what each declares. Searching the
source files makes a new index; answering from the stored one lists no
folder and opens no source file. Which of the two a call does depends on
what the call promises:

| Call | In a command (`md compose`, `md schema validate`) | In the editor |
| --- | --- | --- |
| `get_symbols()`, `find_symbol()` | searches the source files, so an edit you just saved is in the answer | answers from the stored index |
| `get_public_symbols()` | answers from the stored index if that was checked against the files within the last hour, else searches them first | answers from the stored index |

For example, after you add `pub fn attach()` to a package and save it,
`{{ find_symbol('attach') }}` finds it at once, while a suggestion list built
from `get_public_symbols()` may not offer it until the hour is over or
something else searches the same package. A suggestion list is meant to be
fast and only advises, so a name missing from it is still a valid value.

In the editor a scope that was never indexed answers `[]` (or `null`). The
scope is checked in the background when a document first asks about it and
again whenever one of its source files changes, so the stored index follows
your edits (see
[Schema Slots](./schemas/schema-slots.md#in-the-editor)).

Within one composition each scope is searched at most once and shared by
every call. The source files behind an answer are recorded as its inputs
whether they were opened or only looked up in the index.

**Files a schema slot may not read.** Inside a schema slot, a file the slot
may not read is never opened and never appears in an answer, not even from
an index that another command made with permission to read it. An index made
without reading every file is kept apart and is used only by other
permission-checked readers, so it never shortens an ordinary command's
answer. Inside a slot, too, "the document" is the document being validated,
not the schema file the slot is written in, so one shared schema offers
each document its own package's names (see
[Schema Slots](./schemas/schema-slots.md#symbol-queries-search-the-validated-document)).

**When a call fails.** A failed call stops composition with a registered
code a `failure` handler can match on `err.code`, with typed facts in
`err.detail` (see `darkmatter/docs/errors/user-events.md`):

- `blast_radius()` fails with the report's own codes, such as
  `blast-radius/invalid-base` with `err.detail.requested` and
  `err.detail.reason`.
- A symbol query that is not valid fails with
  `blast-radius/invalid-symbol-query` (`err.detail.query`,
  `err.detail.reason`, such as `empty_name` for `src/**#`).
- A symbol cache that cannot be opened (or that is another program's
  database) fails with `blast-radius/symbol-index-unavailable`. It is a recoverable read failure,
  so `try(get_public_symbols(), [])` gives `[]` instead.

```yaml
failure:
    - when: "err.code == 'blast-radius/invalid-base'"
      then:
          - warn: "Base {{ err.detail.requested }} is not a local commit ({{ err.detail.reason }})."
```

## The report

Every field is always present: an unknown value is `null` and an empty list
is `[]`. Paths are relative to the checkout root and use `/`.

```json
{
  "version": 1,
  "base": { "requested": "default", "commit": "0123456789abcdef0123456789abcdef01234567" },
  "changes": [
    {
      "status": "moved",
      "current": {
        "path": "darkmatter/lib/src/user_events/event.rs",
        "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
      },
      "base": {
        "path": "darkmatter/lib/src/user_events/record.rs",
        "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
      },
      "language": "rust",
      "analysis": "compared",
      "declarations": [
        {
          "qualified_name": "UserEvent::title",
          "kind": "method",
          "change": "modified",
          "classes": ["signature"],
          "exported": true,
          "test": false,
          "interface_changed": true,
          "current": { "line": 10, "column": 5, "end_line": 12, "end_column": 6 },
          "base": { "line": 8, "column": 5, "end_line": 10, "end_column": 6 }
        }
      ]
    }
  ],
  "brackets": [],
  "documents": [],
  "coverage": [
    { "stage": "changes", "scope": { "kind": "repository" }, "status": "searched", "reason": null }
  ],
  "diagnostics": []
}
```

| Field | Contents |
| --- | --- |
| `version` | Always `1`. Tree Hugger's package-level `hug blast-radius` report has its own version. |
| `base` | The base as requested (`head`, `upstream`, `default`, or a ref as written) and the pinned commit; `commit` is `null` only for `head` on a repository with no commits. |
| `changes` | One row per changed file. A move is one row with both `current` and `base`; an addition has `base: null` and a deletion `current: null`. Each side names its owning package by manifest; a deleted file's owner comes from the base. |
| `brackets` | Test runs in workflow order (below). |
| `documents` | Documents that may need an edit, each with every reason on one row. |
| `coverage` | What each stage searched, for which scope, with a typed reason when it was `skipped` or `limited`. |
| `diagnostics` | Findings about authored `blast-radius` entries, in Darkmatter's diagnostic record format. |

### Changed files

`analysis` says whether a file's declarations were compared: `compared`,
`not_source` (no language claims the file, such as a document or fixture),
`grammar_unavailable` (the language is recognized but this build leaves out
its grammar; see `tree-hugger/docs/grammar-tiers.md`), `unreadable`, or
`parse_failed`. A file is listed even when nothing in it could be analyzed.

Each declaration change is `added`, `removed`, or `modified`; a modified
declaration lists its `classes` (`signature`, `body`, `docs`,
`formatting`). `interface_changed` is true for an exported, non-test
declaration that was added, removed, or changed in signature or visibility.

### Brackets

| `bracket` | Meaning |
| --- | --- |
| `1` | Tests, in the packages that run in full, that a changed declaration reaches or that read a changed file. |
| `2` | Each changed package in full (`run: "full_package"`), plus focused runs of tests elsewhere that read a changed file (`run: "changed_input"`). |
| `3` | Tests in packages that depend on a changed shared interface (`run: "narrowed"`). |

Each entry has a `status` (`proposed`, `skipped`, or `needs_review`) and,
when it is not simply proposed, a `reason` (`seam_unchanged`,
`covered_by_full_run`, `no_trusted_selector`, `evidence_incomplete`,
`too_large_for_full_run`). A bracket 2 entry carries the package's `seam`
decision: `changed` with the `triggers` that changed it, `unchanged`, or
`undetermined` when no trigger was found but the search was incomplete.

`launch_directory` is where this repository's `just test` recipes run for
the package: the nearest directory at or above the package whose `justfile`
has a `test` recipe that runs the shared L1 runner (`_test_all` or
`_test_local_all`), such as `darkmatter` for `darkmatter/lib`. It is
separate from `package.area`, and `null` where no such recipe exists; the
selectors still name the runner.

`candidates` lists the tests to run ([below](#how-entries-are-decided)).
`uses` is filled only in bracket 3: the places in that package that use a
changed interface and from which no runnable test was selected. Each is a
witness like a candidate's `evidence`, whose last step is the use itself. A
step is `dangling` when what it names is gone. Both lists are always present.

For example, `kit::api` gained a parameter. `app` calls it, but the only test
of that code starts the built program, so no test can be traced to the call:

```json
{
  "bracket": 3,
  "run": "narrowed",
  "status": "needs_review",
  "package": { "manifest": "app/lib/Cargo.toml", "name": "app", "area": "app" },
  "launch_directory": "app",
  "seam": null,
  "candidates": [],
  "uses": [
    {
      "kind": "reference",
      "steps": [
        {
          "location": {
            "path": "app/lib/src/lib.rs",
            "range": { "line": 2, "column": 5, "end_line": 2, "end_column": 13 }
          },
          "owner": "start",
          "dangling": false
        }
      ]
    }
  ],
  "reason": "no_trusted_selector"
}
```

#### How entries are decided

```mermaid
flowchart TD
    changes["Changed files and declarations"] --> b1["Bracket 1: tests of the packages<br/>that run in full"]
    changes --> full["Bracket 2: each changed Cargo package in full,<br/>with its seam decision"]
    reads["Tests that read a changed file"] -->|"the test's package runs in full"| b1
    reads -->|"the test's package does not"| input["Bracket 2: changed_input run"]
    full -->|"seam changed or undetermined"| b3["Bracket 3: each consumer package"]
    full -->|"seam unchanged"| skip["Bracket 3: consumer skipped<br/>(seam_unchanged)"]
```

- **A package runs in full** (bracket 2, `full_package`) when a file it owns
  changed on either side (a deleted file counts for the package that owned
  it at the base), when a changed `Cargo.lock` or workspace `Cargo.toml` is
  attributed to it, or when its shipped code embeds, or may embed, a changed
  file. A
  workspace member that a changed lockfile or workspace manifest can neither
  attribute nor clear gets a `needs_review` entry with reason
  `evidence_incomplete` and no `seam`.
- **Bracket 1** lists, per package that runs in full, the tests its changed
  declarations reach in that package (a changed test at distance `0`) and
  the tests in it that read a changed file. Where a test binary is proved to
  read the file but no test in it can be narrowed, the candidate selects the
  whole binary (`name_match: "whole_binary"`). A package with no such
  candidate has no bracket 1 entry.
- **A test is always listed under its own package**, with that package's
  launch directory, even when the code that reads the changed file is in
  another one. If `kit::render()` embeds `message.txt` and a test of `app`
  calls it, an edit to `message.txt` lists that test under `app`.
- **A changed-input run** (bracket 2, `changed_input`) is proposed for a
  package that does not run in full but has tests that read a changed file,
  directly or through another package's code. It is `needs_review` with
  `no_trusted_selector` when none of them is placed, or when test code reads
  the file but no test was found for it in any package.
- **Bracket 3** has at most one entry per consumer package, combining every
  changed package it depends on:

  | The consumer… | `status` | `reason` |
  | --- | --- | --- |
  | already runs in full in bracket 2 | `skipped` | `covered_by_full_run` |
  | has a placed test that reaches a changed interface | `proposed` | `null` |
  | uses a changed interface, but no placed test reaches that use | `needs_review` | `no_trusted_selector` |
  | only mentions its name, without proof that it is the same item | `needs_review` | `evidence_incomplete` |
  | has no use that was found, and the search could not be completed | `needs_review` | `evidence_incomplete` |
  | depends on a package whose seam is `undetermined` | `needs_review` | `evidence_incomplete` |
  | depends only on packages whose seam is `unchanged` | `skipped` (no candidates) | `seam_unchanged` |

  The first row that fits decides. Only what changed the interface counts:
  when one function's signature and another function's body changed, a
  consumer that calls only the second does not use the changed interface.

  A use stays a use when the change breaks it or sends it elsewhere. A call
  of a removed or no longer public item is listed as `dangling`; a call
  through a `pub use` that now names another item is listed and not
  `dangling`.

  A consumer gets no entry only when a complete search found no use beyond
  those whose tests its changed-input run already selects. The search is
  incomplete when:

  - a source of either package could not be read or parsed, or the package's
    configuration limits name resolution;
  - any trigger of the changed seam is an integration test or golden file,
    which names nothing a search could look for, even when other triggers do;
  - the changed package's inspection was incomplete in a way that would make
    an otherwise unchanged seam [`undetermined`](#the-seam-decision), so there
    may be more changes than the ones found;
  - the changed package's shipped code embeds a changed file, and not everyone
    who receives its text can be found. The embed is outside any function,
    constant, or other declaration; that declaration is gone, or several
    `#[cfg]` variants share its name; its own package uses it only by name
    (`page.text()` on a value whose type is not written); or it can be used
    without its name (`format!("{page}")` calls a `Display` implementation).

  For example, `kit::api` gains a parameter and `tests/golden/out.txt` of
  `kit` changes in the same edit. `app` depends on `kit` and never calls
  `api`:

  | What changed in `kit` | Entry of `app` |
  | --- | --- |
  | only `api` | none: every possible use of `api` was looked for |
  | `api` and the golden file | `needs_review`, `evidence_incomplete`: the golden file says some behavior changed, not which function's |

  Two limits do not count, because they would put almost every consumer up
  for review: helpers beyond `depth`, and dependency declarations that lead
  to no package of the checkout (such as registry crates). Both stay in
  `coverage`.

#### The seam decision

A package's seam (its shared interface) is `changed` when any of these
changed, each listed as a trigger with its path:

| `kind` | Trigger | Example |
| --- | --- | --- |
| `exported_declaration` | an exported non-test declaration added, removed, or changed in signature or visibility (`declaration` names the exported path); a public method, field, variant, or trait item of an exported type counts | `pub fn api(value: u32)`, or the method `Gauge::read`, gains a parameter |
| `public_reexport` | a `pub use` alias or re-export added, removed, or pointing elsewhere | `pub use api::first as entry` becomes `api::second` |
| `integration_test` | an existing Rust file under the package's `tests/` edited, moved (also out of `tests/`), or deleted (adding a test alone does not count) | an assertion in `tests/it.rs` changed |
| `golden_input` | an existing file under `tests/snapshots/`, `tests/golden/`, `tests/goldens/`, or `tests/l1/snapshots/` of the package edited, moved (also out of that directory), or deleted, or one of its tests reads there | `tests/snapshots/out.snap` edited |
| `shipped_embed` | a file the package's shipped code embeds (`include_str!`, `include_bytes!`) | an edited diagnostic template |

It is `undetermined` when no trigger was found but the inspection could
have missed one:

- the package's export view is incomplete (`exports_limited` coverage);
- one of its changed files could not be read, parsed, or analyzed with this
  build's grammars, or one of its unchanged sources could not be read (it may
  embed the changed file);
- a file that embeds a changed file may be part of its library or binary, but
  which module loads that file could not be proved
  (`#[cfg_attr(unix, path = "unix.rs")] mod page;`).

The same gaps count when a trigger was found. The seam is then `changed`, and
a consumer for which nothing certain was found is left for review instead of
being dropped. A changed declaration that may be exported, such as one behind
`pub use inner::*`, is still looked for in the consumers; its uses and tests
are listed there as possible ones, with reason `evidence_incomplete`.

Otherwise the seam is `unchanged`, so a body edit or an added test alone never
runs the dependents.

A candidate test has a `distance` (reference steps from the change, `0` for
a changed test, `null` for a test reached only because it reads a changed
file), a `proof` (`changed_test`, `established`, `resolved`, `name_only`, or
`file_read`), the `source` of the test, the shortest `evidence` witness for
each kind of evidence, and a `selector`. A selector names its runner:

```json
{ "runner": "nextest", "package": "darkmatter", "target_kind": "test", "target_name": "l1",
  "test_name": "events::title", "name_match": "exact",
  "filter": "package(=darkmatter) & binary(=l1) & test(=events::title)" }
```

`filter` is data: pass it as one argument (for example to `just test-slice`
from the launch directory), never through a shell. A test without a runnable
placement has `"runner": "unplaced"`, a `reason`, and whatever nextest facts
are known.

### Documents

The `documents` list names Markdown documents that may need an edit because
of the change. Each row is one document, and every reason for listing it
sits on that row, so a declared entry and an inferred lead can be read
together:

```json
{ "path": "darkmatter/docs/topics/events.md",
  "reasons": [
    { "kind": "declared_symbol", "target": "UserEvent", "matched_path": "darkmatter/lib/src/user_events/record.rs",
      "matched_declaration": "UserEvent", "location": { "line": 3, "column": 7, "end_line": 3, "end_column": 16 } },
    { "kind": "link", "target": "../../lib/src/user_events/record.rs",
      "matched_path": "darkmatter/lib/src/user_events/record.rs", "matched_declaration": null,
      "location": { "line": 12, "column": 1, "end_line": 12, "end_column": 48 } }
  ] }
```

**Which documents are read.** By default: the root `docs/` folder, the root
`README.md`, `.claude/skills/`, and the `docs/` folder and `README.md` of
every package area (so caller skills under `docs/use-skills/` are included).
`document_roots` replaces that list: an explicit relative root (`./docs`)
starts at `relative_roots_from`, an implicit one (`docs`) at the checkout
root, and each must be an existing directory inside the checkout, or the
call fails with `blast-radius/invalid-document-root`. `[]` turns the stage
off. Files ignored by Git, nested checkouts, symbolic links, and `target`,
`node_modules`, `dist`, `build`, and `generated` folders are skipped. Nothing
is composed: documents are read as written, and only static references
count.

**Inferred reasons** need nothing from the author:

| `kind` | When |
| --- | --- |
| `link` | A Markdown link names a changed file (either side, so a deleted file counts). |
| `transclusion` | A `::file` directive includes a changed file, directly or through a chain of static `::file` directives; `target` is the first directive. A `::file` whose target holds `{{ … }}` or `$(…)` is not followed. |
| `code_span` | An inline code span spells the qualified name of a changed declaration, or a qualified suffix of it (`` `Point::norm` ``, `` `api::run` ``), by the same rule as a declared name, and no other declaration in the document's package area answers to it. An unqualified (`` `norm` ``) or ambiguous span adds nothing. |

**Declared reasons** come from a `blast-radius` list in the frontmatter:

```yaml
blast-radius:
    - UserEvent                                          # a name in this package area
    - UserEvent::title                                   # a qualified name
    - darkmatter/lib/src/user_events/record.rs#UserEvent # one declaration in one file
    - darkmatter/user-events/**/event.md                 # a glob
    - ./examples.md                                      # a path beside this document
```

- An entry with `/`, `#`, glob syntax (`*`, `?`, `[`, `{`), or a file
  extension is a path; anything else (including `Geometry.Point`) is a name.
- A name matches a declaration's short name, its qualified name, or a
  qualified suffix of it, spelled exactly. It is looked up in the
  document's package area (its package where there is no area); a document
  outside both must use `path#Name`. A Rust name may start at the modules
  around the file, and a module covers everything declared in it, in its own
  files too (see [Modules](#modules-and-their-files)).
- A path without `./` or `../` starts at the checkout root, so moving the
  document does not change what it names; `./` and `../` start beside the
  document. A folder covers every file below it.
- `declared_symbol` is added when the entry selects a changed declaration,
  `declared_path` when it selects a changed file.

#### Modules and their files

A Rust module is usually a `mod` line in one file and its code in another.
An entry naming the module covers both:

```rust
// kit/lib/src/lib.rs
pub mod api;

// kit/lib/src/api.rs
pub fn run() -> u32 { 1 }
```

| Entry | Selects | Flagged when `run` is edited or removed |
| --- | --- | --- |
| `api` | the module: its `mod` line and everything in `api.rs` and the files below it | yes |
| `kit/lib/src/lib.rs#api` | the same module, named by the file that writes its `mod` line | yes |
| `api::run` | the function | yes |
| `kit/lib/src/api.rs#run` | the function | yes |
| `kit/lib/src/lib.rs#api::run` | nothing (`missing-symbol`): `path#Name` looks only in that file, and `run` is written in `api.rs` | |

The reason's `matched_path` and `matched_declaration` name what changed:
here `kit/lib/src/api.rs` and `run`.

- Which file belongs to which module comes from the `mod` items themselves,
  followed from each crate root, so `api/mod.rs`, nested modules
  (`api::deep::run`), `mod outer { mod api; }`, and `#[path = "…"]` all
  work. A file that no `mod` item reaches belongs to no module, wherever it
  is stored.
- The working tree and the base are each judged by their own `mod` items.
  Removing a function from a module flags the module's documents, and so does
  deleting `api.rs`. When the `mod` line itself goes, the entry is also
  `outdated-entry`; the reasons are then the module and whatever in it
  changed, not its unedited functions.
- A module name starts at any module on the way from the crate root, without
  the crate name: `outer::api::run` or `api::run`, never `crate::api::run` or
  `kit::api::run`.
- When `lib.rs` and `main.rs` both write `mod api;`, `api::run` is still one
  function, but `api` names two `mod` lines and is ambiguous: name one with
  `path#api`.
- A file whose place is uncertain counts as being in no module: one chosen
  by `#[cfg_attr(…, path = "…")]`, a name with both `api.rs` and
  `api/mod.rs`, or a source outside a Cargo package. Use `path#Name` there.
- Write names without `r#`: `type` for `mod r#type;`.

#### Findings about entries

Every entry is checked on every run, even when nothing changed, and a
problem is reported in `diagnostics` at the list item:

| Code | When |
| --- | --- |
| `blast-radius/malformed-entry` | The value is not a list (located at the key), an item is not a string, or a string is empty or a malformed `path#Name`. |
| `blast-radius/missing-symbol`, `blast-radius/missing-path` | Nothing matches in the working tree or at the base. |
| `blast-radius/ambiguous-symbol` | The name selects several declarations on one side; the candidates are listed with that side. |
| `blast-radius/outdated-entry` | The target exists only at the base (removed or moved). The document still gets its declared reason. |
| `blast-radius/uncheckable-entry` | A needed file was refused or unreadable, a grammar is not in this build, the name has no package area to look in, or the entry leaves the checkout. |

A missing key, `blast-radius:` with no value, and `blast-radius: []` declare
nothing. A frontmatter that does not load (a duplicate `blast-radius` key,
for example) is reported with the frontmatter loader's own located error.

`documents` coverage has one record per root: `searched`, or `limited` with
`read_denied` or `read_failed` when a folder or document under it could not
be read. Turning the stage off records the repository as `skipped` with
reason `disabled`.

### Coverage

A record names a `stage` (`changes`, `declarations`, `references`,
`input_reads`, `dependents`, `documents`), a `scope` (`repository`, a
`package` by manifest, a `path`, or a `document_root`), a `status`
(`searched`, `skipped`, `limited`), and a `reason`, which is `null` exactly
when the status is `searched`. An empty list elsewhere in the report means
"nothing found" only for the scopes recorded here as `searched`. Every stage
that ran has a `searched` record for the repository, even when it found
nothing.

| `reason` | Meaning |
| --- | --- |
| `depth_truncated` | the reference search stopped at the requested depth with callers left unseen |
| `unsupported_language` | test selection does not cover the file's language, or its package is not a Cargo package |
| `grammar_unavailable` | this build leaves out the language's grammar |
| `read_failed`, `read_denied`, `parse_failed` | a file could not be read, was refused, or parsed only with errors |
| `manifest_invalid` | a manifest or lockfile is malformed |
| `unplaced_selector` | a reached test (at the `path` scope) has no runnable selector |
| `outside_repository` | consumers outside this repository are never searched (always present, `skipped`) |
| `config_limited` | package configuration limited what the resolver could prove |
| `dependency_edge_limited` | a Cargo dependency declaration (optional, registry, target-conditional, …) proves no edge |
| `incomplete_sources`, `provider_not_captured` | a package on a cross-package route was damaged or not captured |
| `exports_limited` | the package's export view is incomplete, so its seam can be `undetermined` |
| `input_rules_unavailable`, `seam_unchanged`, `disabled` | input-read rules could not be applied; a stage did not run because the seam is unchanged; the caller turned the stage off |

## Ordering

The report always comes back in one order:

- `changes` by current path (base path for a deletion), then base path;
  declarations by qualified name, kind, change, then position
- `brackets` by bracket, then package manifest, then run kind; candidates by
  distance (candidates with no distance after all numbered ones), then proof
  from strongest (`changed_test`) to weakest (`file_read`), then selector and
  source
- `documents` by path; reasons by location, kind, then target
- `coverage` by stage, scope, status, then reason
- `diagnostics` by file, line, column, code, then message

Exact duplicate coverage records, document reasons, witnesses, and seam
triggers are removed.
