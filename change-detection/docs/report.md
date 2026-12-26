# Change report (schema version 1)

The `change` command and the `change-detection` library describe what a
change touched and what it *may* affect. Both produce the same report. This
page explains every part of it so you can read a report, script against
`change --json`, or tell what a report does and does not prove.
[How change detection works](overview.md) introduces the comparison modes
and the evidence model, and [the `change` command](cli.md) covers the
command's options and output streams.

The machine-readable definition is
[`change-report-v1.schema.json`](change-report-v1.schema.json) (JSON Schema
Draft 2020-12). When this page and the schema disagree, the schema is right
and this page is fixed.

## What a report is for

A report answers three questions about one comparison:

1. **What changed?** Files, configuration keys, Rust declarations, Cargo
   dependencies, and tests, each with its old and new side.
2. **What may be affected?** Packages that depend on a changed package,
   documents that declare a changed file in `blast_radius`, and tests that read
   a changed file. Each effect says *why* (its origin) and *how* (the
   connecting path).
3. **What could not be analyzed?** Every gap is a `limit`. An empty
   `relationships` list never means "nothing else is affected"; read
   `limits` before you conclude anything.

A report is advisory. It is not a test plan, it does not decide which CI
work runs, and it is not evidence that any test passed.

```mermaid
flowchart LR
    req[AnalysisRequest] --> cap[Capture both sides once]
    cap -->|failed| failed[outcome: failed]
    cap --> files[files]
    files --> cfg[config_changes]
    files --> rust[declarations / test_changes]
    files --> cargo[dependency_changes + owners]
    files --> docs[documentation candidates]
    cargo --> rel[relationships]
    rust --> rel
    docs --> rel
    cfg --> out[Report]
    rel --> out
    cap -->|selected entry changed while reading| partial[outcome: partial]
```

## Reading the top level

Every report has exactly these keys. Result collections are always present;
an empty one is `[]`.

| Key | Meaning |
|---|---|
| `schema_version` | Always `1` for this schema. |
| `analyzer_version` | Currently `8`. Increases whenever what the analyzer reports changes. Compare reports only when both numbers match. |
| `outcome` | `completed`, `partial`, or `failed` (see [Outcomes](#outcomes)). |
| `comparison` | What was compared and the identities of both captured sides. |
| `files` | One row per changed path. |
| `config_changes` | Changed keys in TOML, JSON, and YAML files. |
| `declarations` | Rust declarations on either side of a changed Rust file. |
| `dependency_changes` | Cargo manifest dependency declarations and `Cargo.lock` package rows. |
| `test_changes` | Test declarations that were added, removed, or modified. |
| `relationships` | Possible effects, each with its origin and connecting path. |
| `limits` | What the analysis could not establish. |
| `diagnostics` | Problems found in the inputs, with a stable code and location. |

## Outcomes

| Outcome | Exit code | Meaning |
|---|---|---|
| `completed` | `0` | Both sides were captured. Limits (an unsupported language, a malformed config file) do not change this. |
| `partial` | `1` | Some required input could not be captured reliably, but other results are usable. The affected paths have `capture_*` diagnostics. |
| `failed` | `1` | The comparison could not be performed: a bad revision, a conflicted index, a missing object. No result collection describes the comparison. |

Exit code `2` is an argument error and produces no report.

## Comparison and identities

The `comparison` object says what the two sides are.

| `mode` | Old side (`base`) | New side (`head`) |
|---|---|---|
| `worktree` | `HEAD` (or `empty` when unborn) | Final on-disk bytes of tracked and nonignored untracked files |
| `staged` | `HEAD` (or `empty`) | The index |
| `commits` | `--base` commit tree | `--head` commit tree |

In `worktree` mode, a tracked path the index marks **skip-worktree** is
still looked for on disk. Git sets that flag on every file outside a sparse
checkout's selected directories, and `git update-index --skip-worktree` sets
it by hand. When nothing is at the path, Git treats the absence as matching
the index, so the new side keeps the indexed entry and no deletion is
reported. When a file, link, or initialized submodule is there, it is
captured exactly like any other tracked path, even though `git status` may
not show it. A sparse index stores an excluded directory as one entry; it is
expanded into one path per file it holds.

One case is not covered. When `core.ignorecase` is `false` (the default on
Linux), the walk for untracked files does not enter a directory the sparse
checkout excludes. So a **new, untracked** file created there is not
listed. For example, after `git sparse-checkout set --cone in`, a new
`out/notes.txt` produces no row, while a recreated tracked `out/settings.toml`
is still reported. Ignore rules, submodule boundaries, and tracked paths
are handled as in a full checkout.

For example, after `git sparse-checkout set --cone in`, the excluded
`out/settings.toml` is removed from disk and `change` reports nothing. If
`out/settings.toml` is then recreated with `timeout = 20` instead of
`timeout = 10`, the report shows it as `modified` with `unstaged: true` and
a `["timeout"]` configuration change, as in a full checkout.

A **side identity** (`inventory_id`) is a BLAKE3 digest that changes whenever
anything captured on that side changes. A **comparison identity**
(`comparison_id`) combines both side identities, the mode, the analyzer
version, the analysis options, any supplied test-input facts, and, when a
document declares a host- or root-sensitive `blast_radius` path, how that path
was interpreted. Two reports with the same `comparison_id` describe the same
inputs analyzed the same way. Identities never include clocks or host names,
and no absolute path appears in a report.

The same commits produce the same `comparison_id` on any machine as long as
every `blast_radius` declaration uses portable slash-separated relative paths
(such as `src/lib.rs` or `./src/./lib.rs`). Two kinds of `blast_radius` entry
can be interpreted differently across locations or operating systems:

- **Rooted paths** (such as `/home/me/repo/src/lib.rs` or `C:\repo\src\lib.rs`):
  such an entry names a repository file only when it lies under the analyzed
  checkout's root, so moving the checkout or analyzing a bare clone changes its
  meaning.
- **Native relative spellings** (entries containing `\`, starting with a
  Windows drive prefix such as `C:src/lib.rs`, or normalizing to one such as
  `./C:src/lib.rs`): documentation matching uses native `Path` parsing, so
  Windows splits `src\lib.rs` into `src/lib.rs` and rejects `C:src/lib.rs` and
  `./C:src/lib.rs` as invalid, whereas Unix treats `\` and `C:` as ordinary
  filename characters.

Whenever a document on either side contains any rooted, backslash-bearing, or
drive-prefixed entry, `comparison_id` also binds each such entry and the
repository target (or rejection) documentation matching produced for it:

| Context | Declaration | Interpreted target | Identity |
|---|---|---|---|
| Checkout at `/work/repo` | `/work/repo/src/lib.rs` | `src/lib.rs` (matches) | Distinct |
| Copy at `/tmp/other` or bare clone | `/work/repo/src/lib.rs` | `null` (`blast_radius_invalid_entry`) | Shared across copies that reject it |
| Windows host | `src\lib.rs` | `src/lib.rs` (matches) | Distinct from Unix |
| Unix host | `src\lib.rs` | `src\lib.rs` (literal filename; unresolved unless present) | Distinct from Windows |
| Windows host | `C:src/lib.rs` | `null` (`blast_radius_invalid_entry`) | Distinct from Unix |
| Unix host | `C:src/lib.rs` | `C:src/lib.rs` (unresolved unless present) | Distinct from Windows |

Two contexts that interpret the entries identically (for example, a relocated
checkout and a bare clone that both reject an absolute path) share one
`comparison_id` because they report the same thing. Portable slash-separated
relative entries omit `path_interpretation`, so a repository that uses only
portable paths keeps one identity everywhere.

To compare identities across hosts for the same commits, export the commits
with `git bundle create` and inspect both side inventories and the comparison
identity on each host:

```sh
change repo --base <base> --head <head> --json \
  | jq '{base: .comparison.base.inventory_id, head: .comparison.head.inventory_id, comparison_id: .comparison.comparison_id}'
```

For portable `blast_radius` paths, all three digests match across hosts. For
native spellings such as `src\lib.rs` or `C:src/lib.rs`, `base` and `head`
match while `comparison_id` differs whenever the two hosts interpret the
declaration differently.

### Identity generation 1

`identity_generation: 1` fixes how each digest is computed. All JSON digests
use `biscuit_hash::blake3_hash_json`, which hashes key-order-insensitive
canonical JSON; all byte digests use `biscuit_hash::blake3_hash_bytes`.

| Identity | Input |
|---|---|
| entry `digest` | Raw blob bytes, or a symlink's target bytes. No line-ending conversion. |
| commit side | `{"generation":1,"kind":"commit","commit":…,"tree":…}` |
| empty side | `{"generation":1,"kind":"empty"}` |
| index side | `{"generation":1,"kind":"index","head":…,"entries":[[path,mode,oid],…]}`: one row per stage-zero index entry, byte-sorted by path. An intent-to-add entry (`git add -N`) appends a fourth element, `[path,mode,oid,"intent_to_add"]` |
| worktree side | `{"generation":1,"kind":"worktree","head":…,"index":<index side id>,"entries":[[path,entry,staging],…]}`: one row per path in `HEAD`, the index, or the nonignored untracked files, unchanged paths included, byte-sorted by path |
| `options_digest` | `{"generation":1,"limits":{"file_bytes":8388608,"frontmatter_bytes":1048576,"relationships_per_origin":10000}}`, the [size bounds](#limits-and-diagnostics) (never the starting directory or output mode) |
| `test_input_facts.digest` | The supplied `TestInputFacts` value as JSON, including covered paths that have no records |
| `comparison_id` | `{"generation":1,"mode":…,"analyzer_version":…,"base":<id>,"head":<id>,"options":<digest>,"facts":<digest or null>}`, plus `"path_interpretation":<digest>` when at least one rooted, backslash-bearing, or drive-prefixed `blast_radius` string was read |
| path interpretation | `[[side,raw,target],…]`, sorted and deduplicated (`old` before `new`): one row per rooted, backslash-bearing, or drive-prefixed `blast_radius` string read from a Markdown document on that side, its exact frontmatter spelling, and the slash-separated repository target accepted by documentation matching (or `null` when rejected as invalid) |
| local repository `id` | The normalized common Git directory; remotes are never read |

In these rows, `head` is the `HEAD` commit ID, or `null` when the
repository is unborn. A `path` is the [path object](#paths-and-locations),
`mode` the octal mode string (such as `"100644"`), and `oid` the Git object
ID. An intent-to-add entry records only that the path will be added, so Git
gives it the empty blob's ID. Without the marker it would hash like an
ordinarily staged empty file, which produces a different report.

A worktree row's `entry` is the captured on-disk entry in the form of a
file row's `new_entry`, or `null` for a deleted path. A skip-worktree path
with nothing on disk is not deleted: its `entry` is the indexed entry, as if
those bytes were on disk, and its staging flags are computed from it (all
`false` when the index matches `HEAD`). Each file under a sparse directory
entry has its own row. Its `staging` is the form of a file row's `staging`. For a path the report lists as added,
modified, or deleted, both repeat that row's values. An unchanged tracked file has the entry of its bytes and
`{"staged":false,"unstaged":false,"untracked":false}`.

For example, after `git add -N draft.md` on a new empty file beside a
committed `keep.txt`, the index side hashes:

```json
{"generation": 1, "kind": "index", "head": "<HEAD commit>", "entries": [
  [{"utf8": "draft.md"}, "100644", "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", "intent_to_add"],
  [{"utf8": "keep.txt"}, "100644", "<keep.txt blob>"]
]}
```

After `git add draft.md`, the `draft.md` row loses its fourth element and
the side identity changes.

A failed or partial side omits `inventory_id` and has `complete: false`, and
the report then omits `comparison_id`. A caller may pass its own repository
identifier; it is opaque and must not be secret.

## Paths and locations

A path is an object, so non-UTF-8 Git names survive:

```json
{"utf8": "lib/src/parser.rs"}
{"hex": "6c69622f666f80"}
```

`hex` is lowercase, two digits per byte, and used only when the bytes are not
valid UTF-8. Components are always separated by `/`. Records are sorted by
raw path bytes. A path a host cannot create (for example a Windows-reserved
name) still appears in a `commits` or `staged` report, which read only Git
objects; in `worktree` mode it produces a path-scoped
`path_not_materializable` diagnostic and a `partial` report. A
skip-worktree path with such a name cannot be on disk, so it keeps its
indexed entry instead. On a case-insensitive host (`core.ignorecase`), two
inventory paths whose names differ only in case, such as `Dup.txt` and
`dup.txt`, cannot be told apart on disk: each gets a path-scoped
`path_ambiguous` diagnostic and the report is `partial`. Skip-worktree paths
are the exception while nothing is on disk; they keep their indexed entries.

A location is a `span` of `position`s: one-based `line` and `column`, plus
the zero-based UTF-8 `byte` offset. The `end` position is exclusive and is
absent when the parser can only establish where a value starts. The column
counts Unicode scalar values from the start of the line.

What ends a line depends on the input:

- In configuration files and Markdown frontmatter, LF, CRLF, and a lone CR
  each end one line, as the YAML and JSON readers do. A guide whose
  third line is `kind: 42` reports that value at line 3, column 7 whether
  its lines end in LF, CRLF, or CR; only `byte` differs. TOML (including
  `Cargo.toml` and `Cargo.lock`) rejects a lone CR as a malformed document,
  and that diagnostic is located the same way.
- In Rust source, only LF ends a line, matching rustc's line numbers. This
  applies to declaration spans, Rust limits, and `changed_ranges`.

## Files

Each `files` row has the old and/or new path, the entry on each side, one
primary `kind`, and three independent flags:

| `kind` | When |
|---|---|
| `added` / `deleted` | The path exists on one side only. |
| `modified` | Same path, different content or mode. A chmod-only change is `modified` with only `mode_changed: true`. |
| `renamed` | A removed path and an added path with identical bytes (or gitlink pointer) and the same entry type, paired one-to-one. `rename_evidence` says which. Ambiguous pairings stay as separate `deleted` and `added` rows. |
| `type_changed` | A blob became a symlink, a gitlink, or the reverse. When a file becomes a directory, the old leaf is a `deleted` or `type_changed` row and each new leaf below it is its own row. |
| `unchanged_on_disk` | Worktree mode only: the path was staged, but its final disk entry equals `HEAD`. The `staging.staged_entry` keeps what was staged. A staged addition that was then deleted from disk still has a row with no entries on either side. |

An entry is a `blob` (mode `100644` or `100755`) or `symlink` (`120000`)
with the BLAKE3 `digest` of its bytes, or a `gitlink` (`160000`) with the
`commit` it points at. The analyzer never follows a symlink or opens a
submodule's contents.

`staging` appears in the local modes and says whether the change was staged,
unstaged, untracked, or an intent-to-add entry. `owners` gives the Cargo
package that owns the path on each side; a deleted file keeps its old owner.
Its `area` is a display grouping derived from the manifest directory
(`sniff/lib` belongs to area `sniff`); a top-level package such as `app` has
no area, so the field is omitted.
`analysis` names the detailed analysis that ran (`rust`, `toml`, `json`,
`yaml`, `markdown_frontmatter`) or `file_level` with the reason in `limits`.
Each side of a renamed file is classified by its own path: sides in the same
domain compare together, while a move that enters, leaves, or crosses domains
analyzes each supported side in its own domain (and records a side-scoped
limit for any unsupported side). When both sides succeed in different detailed
analyzers, `analysis` names the new side's analyzer; otherwise it names
whichever side ran a detailed analysis.
A side that cannot be read (over the size bound, or a failed read) keeps its
own limit or diagnostic and contributes nothing. When the other side is in
the same domain, the row stays `file_level`, because comparing the readable
side alone would report every key or declaration as added or removed. When
the other side is in a different domain, it is still analyzed alone: moving
an over-8 MiB `guide.md` to `guide.md.disabled` gives an
`analysis_limit_reached` limit on `guide.md.disabled`'s side and a
`markdown_frontmatter` row.
`unassigned_ranges` lists the lines of changed text that belongs to no
extracted declaration, or to source the parser could only recover. Changed
text is located within each changed line block, so an unchanged declaration
on the same line does not hide an edit beside it:

```rust
impl Display for Report { fn fmt(&self, f: &mut Formatter) -> Result { Ok(()) } }
// changed to
impl Debug for Report { fn fmt(&self, f: &mut Formatter) -> Result { Ok(()) } }
```

Here `Report::fmt` is `unchanged`, the line is an `outside_declarations`
range on both sides, and the trait `impl` header gets a located
`trait_dispatch` limit. `use` items and `impl` headers are not declarations,
so their edits always appear here. Whitespace counts only on an inserted or
deleted line that no declaration touches, or beside other text outside every
declaration: the line break ending a declaration's own line is not a change
outside it. Inside a macro invocation outside every declaration (such as a
top-level `m!("a\n   \nb");`) whitespace always counts, because it may be
part of a string the macro receives.

## Configuration changes

TOML (`.toml`, `Cargo.lock`), JSON (`.json`), and YAML (`.yaml`, `.yml`) are
compared as values, never as text. Suffixes match case-insensitively.

- `key` is an array of literal key segments: `["service.timeout"]` and
  `["service","timeout"]` are different keys. `[]` is the document root.
- Mapping order is ignored. Arrays are compared in order and reported whole.
- Types are exact: `1`, `1.0`, and `"1"` all differ, and TOML dates and times
  have their own types.
- `bytes_only` (with `key: []`) means the bytes changed and the values did not.
- Values themselves are **never** reported, only key, type, and location.

If either side is malformed (a duplicate key, trailing content, a YAML tag or
non-string key, a second YAML document), the file keeps its `files` row,
gets a located diagnostic, and a `structured_comparison_unavailable` limit
with `analysis: config`; no `config_changes` are reported for it. The same
code with `analysis: cargo` marks an unreadable region of a Cargo manifest
(see [Dependency changes](#dependency-changes)) and does not stop that
file's configuration comparison.

## Declarations

For a changed Rust file, every declaration on either side appears once.
Declarations pair across sides only by the same file pair, the same chain of
containing declarations, the same kind, and the same in-file name. Matching
treats `r#helper` and `helper` as the same Rust identifier. The declaration
record retains its written spelling. Duplicate names stay unpaired with an
`ambiguous_declaration_match` limit.

A declaration's span is its whole item, from its outer attributes and
documentation (which stay attached across ordinary comments between them
and the item) to its end: a constant's initializer, a `macro_rules!`
definition's rules, a field's type, and an enum variant's payload and
discriminant are all part of it, so editing any of them modifies that
declaration. A field or variant edit modifies its parent too.

`facets` holds a flag for each supported comparison: `body`, `signature`,
`visibility`, `attributes`, `documentation`. An absent flag means the facet
was not compared. An item without a body (a constant, static,
`macro_rules!` definition, field, or variant) has no `body` flag: an edit
to its initializer, rules, type, or payload sets `signature`.
Text is compared with whitespace runs outside string and character
literals treated as one space; whitespace inside a literal (a
`#[doc = "…"]` paragraph break, a string initializer) is part of its facet.
A paired declaration is `modified` whenever its span's text differs at all,
and `unchanged` only when it is byte-identical. `other_text_changed` covers
edits that fall outside every facet, or that a facet's comparison treats as
equal: joining an attribute's arguments wrapped over two lines onto one
line, re-indenting a header, or editing a
comment between the attributes and the item sets only
`other_text_changed`. `possible_interface_change` marks a visible
header edit; it is not a compiler judgment. `changed_ranges` gives the
changed line ranges inside the declaration.

`roles` combines what each compared side establishes. A declaration
marked as a test in its own source has the test role. Other declarations
inherit roles from their file's placements. For example, an ordinary
helper reached through `#[cfg(test)] mod support;` has the test role.
If an unconditional production module also reaches that file, the helper
has both the production and test roles. Integration test, benchmark, and
example targets contribute the test role. A Cargo build script can contribute
the production role to its root and to files reached through literal modules.
Those roles combine with the roles of ordinary targets that share the source.

### Rust analysis limits

Rust facts come from Tree Hugger's analysis of the captured bytes, and its
references are resolved **within one file**. The following always produce
limits or `candidate` relationships rather than established facts:

| Limit code | Why |
|---|---|
| `cross_file_reference` | A reference whose target is in another file. |
| `name_only_reference` | Same-named declarations exist, but syntax does not establish which one. |
| `unresolved_reference` | No supported binding and no in-file candidate. |
| `trait_dispatch` | A call through a trait may run any implementation: a changed trait or trait member, a reference Tree Hugger limited for indirect dispatch, or a changed trait `impl` header (located at the header). |
| `macro_expansion` | A macro invocation or definition changed; its expansion is not analyzed. |
| `conditional_compilation` | A `cfg` or `cfg_attr` guards changed source, including a file reached through a conditional module import. When the limit comes from an inner attribute in the file itself, it points to that attribute. |
| `build_script` | A Cargo build-script source file changed. Any known ordinary target that shares the source retains its identity. |
| `generated_code` | Code generated at build time, or included with `include!`. |
| `runtime_input` | A path or value read at run time. |
| `module_path_unknown` | Literal `mod` and `#[path]` declarations could not establish a module path, including paths that introduce a cycle and routes that reach a `.md` file opening with a frontmatter fence that closes within its first 1 MiB plus 4 KiB, which is not Rust source. A fence that closes later is not recognized, and the file is read as for any other `.md` module. |
| `target_unknown` | The Cargo target could not be established from captured declarations and roots. Rejected discovery settings and conflicting roots can leave an identity unknown on just one side. |
| `invalid_utf8_source` | A `.rs` file that is not UTF-8 gets file-level reporting only. |

Only a reference that Tree Hugger marks `Scoped` with an in-file target becomes
a `file_local` relationship.

## Dependency changes

A `manifest` record describes one dependency declaration, identified by the
declaring manifest, `scope` (`workspace_definition` for
`[workspace.dependencies]`, otherwise `package`), `table` (`normal`, `dev`,
`build`), literal `target` expression, and `alias`. `old` and `new` each give
the package, requirement, `source_class`, sanitized `locator`, optional and
default-feature state, features, and workspace inheritance. `declared_fields`
lists what the manifest wrote; everything else is effective (inherited or a
Cargo default). A state the analyzer cannot establish is `"unestablished"`.

`features` is the effective feature list, sorted and deduplicated, or
`"unestablished"`. An absent `features` and `features = []` both give `[]`.
A list Cargo would reject, as a whole or in any one element, gives
`"unestablished"` beside its located diagnostic, never `[]` or the valid part
of the list. An inherited dependency unions the workspace definition's list
with the member's, so it is `"unestablished"` when either list is, or when
the definition cannot be found:

| Written | `features` |
|---|---|
| no `features` key, or `features = []` | `[]` |
| `features = ["std", "derive", "std"]` | `["derive", "std"]` |
| `features = 123`, `features = "std"`, `features = ["std", 1]`, `features = [1, 2]` | `"unestablished"` |
| workspace `["derive"]`, member `["std", 1]` | `"unestablished"` |

`changed_fields` compares what was established as well as the value: `[]`
on one side and `"unestablished"` on the other is a `features` change. A
rejected `version`, `package`, or git `branch`/`tag`/`rev` is reported as if
absent (no `requirement`, the alias as `package`), but it is still a
`requirement`, `package`, or `source` change against a side where that field
is absent or valid in the declaration that supplies the effective value.
An unusable effective source, rejected `package` name or `workspace`
selector, or mismatched target package prevents an internal path link and
the automatic workspace membership it would establish. Two
`"unestablished"` values compare equal. Diagnostics show what each side rejected.

With `workspace = true`, the workspace definition supplies the package
name, version requirement, and source, including Git references. For
example, adding `path = "other"` beside `workspace = true` leaves the
inherited local path and its reverse effect intact. A diagnostic can
still point to the authored member value, and the configuration diff
shows the key. The ignored key adds no effective dependency change.

The report checks package-authored `default_features` spelling for edition
2024, even when workspace inheritance cannot be resolved. For example,
`pkg = { workspace = true, default_features = true }` gets a diagnostic
at the member's authored value even when `pkg` has no workspace definition.
When a workspace definition uses that spelling, its consumer's edition
determines the effective default. For an edition-2024 consumer, the report
locates the diagnostic at the workspace value. The consumer's state is
`"unestablished"` even when the member writes a valid override. The
same state applies when the consumer's edition is unknown and either
declaration uses the legacy spelling.

A declaration is `added` only when the old side proves it was missing, and
`removed` only when the new side does. A side proves that only for a region
it could read. Each of the following gets a located diagnostic (or the
loader's diagnostic or size limit) and a Cargo
`structured_comparison_unavailable` limit on its side, and a declaration it
would hold is reported neither as added nor as removed:

| Unreadable on one side | Declarations it hides |
|---|---|
| a dependency table that is not a table (`dependencies = 123`, `dev-dependencies = []`, `build_dependencies = ""`) | that table's, in that target expression |
| a legacy `dev_dependencies` or `build_dependencies` table written without the canonical spelling, in edition 2024 or when its edition is unestablished | that table's, in that target expression |
| `target.'cfg(unix)' = 1` | every table under that target expression |
| `target = 1` | every target-conditioned table |
| `workspace.dependencies = 1` or `workspace = 1` | every `[workspace.dependencies]` definition |
| a manifest that cannot be loaded (malformed TOML, not UTF-8, over 8 MiB, a failed read) | every declaration in that manifest (the limit has no location) |

Every other declaration still compares. For example, if the new side
rewrites `[dependencies]` as `dependencies = 123` and also bumps
`tempfile` in `[dev-dependencies]`, the report shows `tempfile` as
`modified` and nothing for the normal dependencies. A member that inherits
from an unreadable `[workspace.dependencies]` is `modified` to unresolved
facts with an `unresolved_inheritance` limit. These still establish
absence: a table that is missing or empty (`[dependencies]` with no entries,
`dependencies = {}`), a manifest with no `package` table (for its package
declarations), and a deleted manifest. A single declaration Cargo would
reject inside a readable table (`serde = 123`) keeps its identity and is
`modified`, with unestablished facts.

For example, changing `[dev-dependencies]` to `[dev_dependencies]` in an
edition-2024 package records a diagnostic at the new table and keeps the
old-side reverse dependency effects. The new table cannot establish path
links or automatic workspace membership. Editions 2015, 2018, and 2021
accept both spellings. When both are written, the canonical spelling supplies
the facts and the report diagnoses the two spellings together.

Locators have userinfo, query, and fragment removed. A `file:` URL or a
locator that cannot be parsed is omitted, with a `locator_omitted`
diagnostic. A local path is shown only when it resolves inside the
repository, and then relative to the repository root.

A `lock` record describes a `Cargo.lock` package row: `added`, `removed`, or
`version_changed` (only when exactly one old and one new row share a name
and source). A lock change never claims which target or feature uses it.
A package record without `source` is a local (path) package.

Diagnostics for written fields in `[[package]]` and legacy `[root]` records
point to the value. For example, a `locator_omitted` diagnostic points to
the rejected `source` value with the locator text omitted from the report.
Missing fields and duplicate package records point to the record header.

A package record Cargo would reject (a missing, empty, or non-string `name`
or `version`; an empty or non-string `source`; an element of `package` that
is not a table) gets a diagnostic and a `lock_resolution_unestablished`
limit at the affected record or list. That side can no longer prove that
a row of the rejected record's name is missing. If the name is unreadable,
that uncertainty extends to every name.

- an `added` row needs the old side to rule its name out,
- a `removed` row needs the new side to rule its name out,
- a `version_changed` pair needs both sides to.

Rows of every other name still compare. For example, if the new side
rewrites `regex`'s `version = "1.0.0"` as `version = 1` and also bumps
`engine` from `0.1.0` to `0.2.0`, the report shows `engine` as
`version_changed` and nothing for `regex`. A lockfile whose package list
cannot be read at all (`package = 1`, or neither `package` nor a legacy
`[root]`) gives no lock records and one `lock_resolution_unestablished`
limit.

## Test changes

A test change describes a **candidate** from a Rust file selected for
analysis. Its identity uses the manifest and package name of the Cargo target,
target kind and name, module path, and test declaration name. The record
gives `package`, `targets`, `module_path` (or `null` when unknown), and
`name`. A compiled test binary can list different names.

Candidate module segments and test names omit the Rust raw identifier prefix
and use Rust's Unicode normalization.
For example, `mod r#async` supplies the segment `async`, and editing
`fn r#probe()` to `fn probe()` keeps the test identity. The spelling edit
still appears in the changed declaration.

When both sides establish different identities, the report uses an
`added` record with `new_path` and a `removed` record with `old_path`.
For example, renaming `tests/probe.rs` to `tests/smoke.rs` can remove the
`probe` target identity and add `smoke` even when the declaration's text
stays identical. Moving a file with a stable explicit target name or a
stable module alias leaves its identity unchanged.

A declaration edit with a stable identity gets a `modified` record
with both paths. When package, target, or module information is incomplete,
`modified` records can carry just the paths that support their identities.
The report includes the relevant limits, including when unchanged text
and incomplete context leave an identity change unestablished. An empty
`targets` array means no target was established for that record. A record
groups targets only when they share the same consuming package, change,
module path, and side attribution.

Cargo targets come from that side's captured manifest and files. For
example, a valid `autotests = true` can discover `tests/probe.rs` as
the test target `probe`. A rejected value such as `autotests = "false"`
leaves that automatic identity unknown and emits a diagnostic. A valid
explicit test target can still have a known name and module path.

A package can compile a file owned by another package. For example,
`app/tests/check.rs` can include `engine/src/support.rs` with
`#[path = "../../engine/src/support.rs"] mod support;`. When both Cargo
targets reach the file, the report can list a test placement in both
packages. The file's `owners` still identifies `engine`. The consuming
package also supplies the test identity for a shared source file with no
Cargo owner.

A literal `#[path]` on an inline module sets its directory.
For example, `#[path = "custom"] mod checks { mod support; }` in
`src/lib.rs` can reach `src/custom/support.rs` with module path
`["checks", "support"]`. Conditional path overrides that cannot be
established leave a `module_path_unknown` limit. Any independently
established route still contributes its identity and roles.

Omitting an auto flag uses Cargo's defaults. For example, writing
`[[test]]` disables automatic test discovery in edition 2015. Starting
with edition 2018, automatic discovery remains enabled. If the edition
is unknown, discovery that depends on this difference is also unknown.
An empty target list supplies no explicit entries.

An unreadable target list can leave automatic targets of that kind
unknown. A rejected explicit entry with a known name or path affects the
conventional targets it would override. For example, a rejected `path`
on an explicit test named `probe` leaves the conventional `probe`
identity unknown while a separately discovered `solo` remains visible.
A path to a file missing from the capture still reserves the explicit name.
If discovery finds two eligible roots for the same name and kind, the
report leaves that identity unknown. Distinct named targets may share a root.
For example, an explicit test with `path = "build.rs"` has its named target
and an empty root module path alongside the `build_script` limit. Conditional
imports that share a file, target and module path contribute one candidate
identity, even when their gates have different roles.

## Relationships

A relationship is a directed possible effect, on one `side`, from a changed
`from` endpoint to a possibly affected `to` endpoint. `via` lists the
intermediate endpoints of an indirect effect, shortest route first, ties
broken by byte-sorted package identity. Cycles are walked once.

| `origin` | Established by |
|---|---|
| `file_local` | A `Scoped` reference inside one Rust file, including a forwarding alias whose source declaration changed. |
| `cargo_declared` | A path dependency declared in a captured manifest, traversed in reverse. `conditional` records a target expression, optional status, or table. |
| `documentation_declared` | A document's `blast_radius` names the changed path on that side. `evidence` gives the field, index, whether the document still exists on the new side, and its `kind` if written. |
| `test_input` | Matching test-input facts (rule `ci-test-inputs-v1`) supplied for that exact side. |
| `candidate` | An advisory link from a forwarding edit, a name-only reference, an eligible cross-package `source-inputs` declaration, or an unresolved target. |

Relationships on the old side stay in the report: a dependency removed by the
change still explains why its former consumer may be affected.

Rust forwarding effects carry `evidence.reexport: true`. For example, changing
`pub use engine::run as start;` to `pub use engine::run as launch;`
records the old `start` and new `launch` forwards. The source endpoint
identifies the written import target and statement location. The destination
identifies the exported name in its module and the written visibility form.
`evidence.occurrence` locates the affected leaf of the import. A grouped import
retains individual leaves, so changing one alias does not select its siblings.

A changed declaration can also have a `file_local` effect on an unchanged
re-export when its path binds within the same file. If the target cannot be
established, the written forward has `unresolved` confidence and a located
`unresolved_reference` limit. A glob is one written forward with unresolved
membership. A cfg-dependent forward has a `conditional_compilation` limit.

The report keeps up to 10,000 distinct relationships per `from` endpoint,
in report order. If combined effects exceed that bound, an
`analysis_limit_reached` impact limit names the affected endpoint.

Use `[package.metadata.ci.tests].source-inputs` to declare a cross-package
source input. For example, `app/Cargo.toml` can list `engine/src/lib.rs`.
The path must use normalized repository-relative spelling and name a regular
source file outside the declaring package on that side. Each rejected element
gets a diagnostic at its position in the manifest. A repeat leaves the first
eligible entry in effect. A deleted source file remains eligible on the old
side. Internal prompt paths are excluded from both declared and supplied
test-input effects. [Test-input rules](../../docs/cicd/test-inputs.md#another-packages-source-source-inputs)

The standalone `change` command supplies no test-input facts, so every
completed or partial report it writes carries a `test_input_facts_missing`
limit. A failed report stops before analysis, so it has no limits; see
[a failed report](#a-failed-report).

## Limits and diagnostics

A **limit** says what was not established: `code`, `analysis` (`capture`,
`config`, `cargo`, `source`, `documentation`, `test_input`, `impact`), and
the `side`, `path`, `origin`, or `location` it applies to.
`analysis_limit_reached` means a size bound was hit: 8 MiB per file per side,
1 MiB of Markdown frontmatter, or 10,000 relationships from one origin.
A Markdown document is read only up to the end of its frontmatter (at most
1 MiB plus 4 KiB for the fence lines), so a long body never hides its
`blast_radius` declarations or makes the file row `file_level`, even when
the other path of a rename is over the 8 MiB bound; only the
frontmatter itself can exceed the bound, and that limit is located at the
document's first line. Frontmatter that is not valid UTF-8 is instead a
`malformed_document` diagnostic at the first bad byte, including a file
that ends partway through a character: a short guide whose last line is
`summary: ` followed by the first two bytes of an em dash reports that
diagnostic at the dash's first byte (column 10 of that line) rather than
the size limit. Only a
character split by the end of the 1 MiB plus 4 KiB window, in a longer
file, is the size limit. Every byte of a document is read once, to compute
its Git object id and digest, but the documentation analyzer reads, and
capture keeps, only the part through the closing fence, at any size. A
document that opens with four or more dashes instead of `---` is kept
through the first line that repeats them, which is all that decides
whether it is a misspelled frontmatter fence (a located
`malformed_document` diagnostic) or a Markdown divider. The
one exception is a worktree file that may be Rust source, below.

Rust module discovery can still read a `.md` file named by
`#[path = "notes.md"]` (or used as a Cargo target root) in full, as long
as the file is not recognized as fenced Markdown:

```mermaid
flowchart TD
    A["Module route reaches a .md file"] --> B{"Opens with a --- block or a run of four or more dashes<br/>closed within the first 1 MiB plus 4 KiB?"}
    B -- yes --> C["module_path_unknown at the .md file on that side;<br/>nothing below it is placed"]
    B -- no --> D{"Full bytes readable within 8 MiB?"}
    D -- yes --> E["Parsed as Rust; the modules it declares are placed"]
    D -- "too large" --> F["analysis_limit_reached at the .md file"]
    D -- "object missing or corrupt" --> G["object_missing or object_unreadable diagnostic"]
```

**Fenced Markdown is never Rust.** A `.md` file that opens with a closed
`---` frontmatter block, or with a run of four or more dashes repeated on
a later line, cannot be Rust source. Module discovery decides this with
the same fence scan the documentation reader uses, which examines only
the first 1 MiB plus 4 KiB of the file (the header window). When the
closing line ends inside that window, the decision comes from the
frontmatter alone, so it is the same in every mode, however long the body
after the closing line is. Rust quoted in
that frontmatter (for example `#[path = "deep.rs"]` under a `summary: |`
value) places nothing. The route ends with a `module_path_unknown` limit
for the `.md` file on that side; a side whose file is still Rust keeps its
placement. Because only the frontmatter decides, an unreadable stored
object is not reported when the captured frontmatter already shows the
file is fenced Markdown.

When the closing line lies past the header window, the scan cannot see
that the fence closes, so the file is not recognized as fenced Markdown.
It then follows the full-read rules below like any other `.md` file, and
the result depends on where its bytes come from. The documentation reader
judges the same document separately: a `---` fence that closes past the
window is reported with the documentation frontmatter size limit, and a
four-dash opener repeated only past the window reads as no frontmatter.

For any other `.md` file, the full read works like this:

| Where the file's bytes come from | Full read for module discovery |
|---|---|
| A commit or the index | Up to the 8 MiB bound, by reading the stored object again; a missing or corrupt object is an `object_missing` or `object_unreadable` diagnostic on that side |
| A worktree file within 1 MiB plus 4 KiB | Yes, from the bytes captured from disk, even when a commit or the index names the same bytes and its stored object cannot be read |
| A worktree file whose bytes match a commit or the index, longer than 1 MiB plus 4 KiB | Up to the 8 MiB bound, by reading the stored object again, as for a commit |
| A worktree file Git does not have, longer than 1 MiB plus 4 KiB | No: `analysis_limit_reached` for that file on the `new` side |

The 8 MiB bound applies to this read as to any other file: a `notes.md`
module padded to 9 MiB gives `analysis_limit_reached` for `notes.md` on
each side that has it, in every mode, and the modules below it are not
placed. That limit belongs to module discovery only. The same document's
frontmatter is still read for documentation matching, whatever its size.

A Git object id names exact bytes, so a disk copy also serves the `old`
side wherever `HEAD` names the same id. For example, when `HEAD` and the
worktree both hold a short `notes.md` module whose stored object is
missing, both sides place the modules below it and no diagnostic is
reported. A side with no captured copy of those bytes still reads the
stored object: a `--base`/`--head` comparison of the same commits, or a
worktree where `notes.md` was deleted, reports `object_missing` for
`notes.md` on that side.

For example, replacing a `notes.md` module with
`---\nsummary: |\n  #[path = "deep.rs"]\n  mod deep;\n---\n` gives a
`module_path_unknown` limit for `notes.md` on the `new` side, and a test
edited in `deep.rs` keeps only its `old` placement at `notes::deep`. The
result is the same in a worktree, staged, or `--base`/`--head`
comparison, with or without a body after the closing line, and with a
four-dash fence. If about 1.2 MiB of YAML is placed before the closing
line instead, the fence is past the header window: an unstaged worktree
file gives `analysis_limit_reached` for `notes.md` on the `new` side,
while once Git has the bytes (staged, committed, or a worktree file that
matches the index) `notes.md` is read as Rust and can place `notes::deep`
on the `new` side.

A **diagnostic** says what was wrong with an input: `code`, `severity`,
`operation`, and where (`side`, `path`, `location`, `field`, `index`). It
never contains parser error text, configuration values, or source.

Records are deduplicated and sorted by all of their identity fields, so
the same inputs produce byte-identical JSON.

## Examples

### A completed report with no changes

```json
{
  "schema_version": 1,
  "analyzer_version": 8,
  "outcome": "completed",
  "comparison": {
    "mode": "commits",
    "identity_generation": 1,
    "repository": {"source": "local", "id": "3b0c7c1f6a3e4f1e8a27c06b4f2e1d9c5a7b8e0f1a2b3c4d5e6f708192a3b4c5"},
    "base": {"kind": "commit", "revision": "main", "commit": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "tree": "1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c", "inventory_id": "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "complete": true},
    "head": {"kind": "commit", "revision": "main", "commit": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "tree": "1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c", "inventory_id": "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "complete": true},
    "options_digest": "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
    "test_input_facts": {"supplied": false},
    "comparison_id": "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3"
  },
  "files": [],
  "config_changes": [],
  "declarations": [],
  "dependency_changes": [],
  "test_changes": [],
  "relationships": [],
  "limits": [
    {"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}
  ],
  "diagnostics": []
}
```

### A failed report

The `--base` revision did not resolve. There is no `comparison_id` and no
result.

```json
{
  "schema_version": 1,
  "analyzer_version": 8,
  "outcome": "failed",
  "comparison": {
    "mode": "commits",
    "identity_generation": 1,
    "repository": {"source": "local", "id": "3b0c7c1f6a3e4f1e8a27c06b4f2e1d9c5a7b8e0f1a2b3c4d5e6f708192a3b4c5"},
    "base": {"kind": "commit", "revision": "no-such-branch", "complete": false},
    "head": {"kind": "commit", "revision": "HEAD", "commit": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "tree": "1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c", "complete": true}
  },
  "files": [],
  "config_changes": [],
  "declarations": [],
  "dependency_changes": [],
  "test_changes": [],
  "relationships": [],
  "limits": [],
  "diagnostics": [
    {"code": "revision_not_found", "severity": "error", "operation": "capture", "side": "old"}
  ]
}
```

### A partial report

A worktree file was replaced while it was being read. The other changed file
is still reported.

```json
{
  "schema_version": 1,
  "analyzer_version": 8,
  "outcome": "partial",
  "comparison": {
    "mode": "worktree",
    "identity_generation": 1,
    "repository": {"source": "local", "id": "3b0c7c1f6a3e4f1e8a27c06b4f2e1d9c5a7b8e0f1a2b3c4d5e6f708192a3b4c5"},
    "base": {"kind": "commit", "commit": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "tree": "1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c", "inventory_id": "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "complete": true},
    "head": {"kind": "worktree", "index_head": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "complete": false},
    "options_digest": "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
    "test_input_facts": {"supplied": false}
  },
  "files": [
    {
      "old_path": {"utf8": "README.md"},
      "new_path": {"utf8": "README.md"},
      "old_entry": {"type": "blob", "mode": "100644", "digest": "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4"},
      "new_entry": {"type": "blob", "mode": "100644", "digest": "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5"},
      "kind": "modified",
      "content_changed": true,
      "mode_changed": false,
      "type_changed": false,
      "staging": {"staged": false, "unstaged": true, "untracked": false},
      "analysis": "markdown_frontmatter"
    }
  ],
  "config_changes": [],
  "declarations": [],
  "dependency_changes": [],
  "test_changes": [],
  "relationships": [],
  "limits": [
    {"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}
  ],
  "diagnostics": [
    {"code": "capture_changed", "severity": "error", "operation": "capture", "side": "new", "path": {"utf8": "lib/src/parser.rs"}}
  ]
}
```

### A non-UTF-8 path and a restored staged path

In worktree mode, `notes/caf\x80.txt` (not valid UTF-8) is new and
untracked, and `lib/src/lib.rs` was edited and staged, then restored on disk.

```json
{
  "schema_version": 1,
  "analyzer_version": 8,
  "outcome": "completed",
  "comparison": {
    "mode": "worktree",
    "identity_generation": 1,
    "repository": {"source": "caller", "id": "rusty-biscuit"},
    "base": {"kind": "commit", "commit": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "tree": "1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c", "inventory_id": "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "complete": true},
    "head": {"kind": "worktree", "index_head": "4aee4f18274eb0bd3d956189d95b60e5234582d8", "inventory_id": "f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6", "complete": true},
    "options_digest": "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
    "test_input_facts": {"supplied": false},
    "comparison_id": "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3"
  },
  "files": [
    {
      "old_path": {"utf8": "lib/src/lib.rs"},
      "new_path": {"utf8": "lib/src/lib.rs"},
      "old_entry": {"type": "blob", "mode": "100644", "digest": "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4"},
      "new_entry": {"type": "blob", "mode": "100644", "digest": "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4"},
      "kind": "unchanged_on_disk",
      "content_changed": false,
      "mode_changed": false,
      "type_changed": false,
      "staging": {
        "staged": true,
        "unstaged": true,
        "untracked": false,
        "staged_entry": {"type": "blob", "mode": "100644", "digest": "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5"}
      },
      "owners": {
        "old": {"package": "example", "manifest": {"utf8": "lib/Cargo.toml"}, "membership": "standalone"},
        "new": {"package": "example", "manifest": {"utf8": "lib/Cargo.toml"}, "membership": "standalone"}
      },
      "analysis": "file_level"
    },
    {
      "new_path": {"hex": "6e6f7465732f636166802e747874"},
      "new_entry": {"type": "blob", "mode": "100644", "digest": "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5"},
      "kind": "added",
      "content_changed": true,
      "mode_changed": false,
      "type_changed": false,
      "staging": {"staged": false, "unstaged": false, "untracked": true},
      "analysis": "file_level"
    }
  ],
  "config_changes": [],
  "declarations": [],
  "dependency_changes": [],
  "test_changes": [],
  "relationships": [],
  "limits": [
    {"code": "unsupported_format", "analysis": "config", "side": "new", "path": {"hex": "6e6f7465732f636166802e747874"}},
    {"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}
  ],
  "diagnostics": []
}
```

The restored file reports no declaration changes, because its final bytes
equal `HEAD`.

### An old-side-only effect

Between two commits, `app` stopped depending on `parser`, and `parser`'s
source changed. On the new side nothing links them, but the old side still
explains why `app` may have been affected.

```json
{
  "schema_version": 1,
  "analyzer_version": 8,
  "outcome": "completed",
  "comparison": {
    "mode": "commits",
    "identity_generation": 1,
    "repository": {"source": "local", "id": "3b0c7c1f6a3e4f1e8a27c06b4f2e1d9c5a7b8e0f1a2b3c4d5e6f708192a3b4c5"},
    "base": {"kind": "commit", "revision": "v1", "commit": "758c39850e70c631b3c564482b15a43746d3e168", "tree": "2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a", "inventory_id": "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1", "complete": true},
    "head": {"kind": "commit", "revision": "v2", "commit": "af7ec2d636f58372725870bbd6fc060be706296b", "tree": "3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b", "inventory_id": "f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6f6", "complete": true},
    "options_digest": "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2",
    "test_input_facts": {"supplied": false},
    "comparison_id": "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3"
  },
  "files": [
    {
      "old_path": {"utf8": "app/Cargo.toml"},
      "new_path": {"utf8": "app/Cargo.toml"},
      "old_entry": {"type": "blob", "mode": "100644", "digest": "d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4d4"},
      "new_entry": {"type": "blob", "mode": "100644", "digest": "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5"},
      "kind": "modified",
      "content_changed": true,
      "mode_changed": false,
      "type_changed": false,
      "owners": {
        "old": {"package": "app", "manifest": {"utf8": "app/Cargo.toml"}, "workspace_root": {"utf8": "Cargo.toml"}, "membership": "member"},
        "new": {"package": "app", "manifest": {"utf8": "app/Cargo.toml"}, "workspace_root": {"utf8": "Cargo.toml"}, "membership": "member"}
      },
      "analysis": "toml"
    },
    {
      "old_path": {"utf8": "parser/src/lib.rs"},
      "new_path": {"utf8": "parser/src/lib.rs"},
      "old_entry": {"type": "blob", "mode": "100644", "digest": "a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7"},
      "new_entry": {"type": "blob", "mode": "100644", "digest": "b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8b8"},
      "kind": "modified",
      "content_changed": true,
      "mode_changed": false,
      "type_changed": false,
      "owners": {
        "old": {"package": "parser", "manifest": {"utf8": "parser/Cargo.toml"}, "workspace_root": {"utf8": "Cargo.toml"}, "membership": "member"},
        "new": {"package": "parser", "manifest": {"utf8": "parser/Cargo.toml"}, "workspace_root": {"utf8": "Cargo.toml"}, "membership": "member"}
      },
      "analysis": "rust"
    }
  ],
  "config_changes": [
    {
      "old_path": {"utf8": "app/Cargo.toml"},
      "new_path": {"utf8": "app/Cargo.toml"},
      "format": "toml",
      "key": ["dependencies", "parser"],
      "change": "removed",
      "old_type": "mapping",
      "old_location": {"start": {"line": 8, "column": 1, "byte": 142}}
    }
  ],
  "declarations": [
    {
      "old_path": {"utf8": "parser/src/lib.rs"},
      "new_path": {"utf8": "parser/src/lib.rs"},
      "change": "modified",
      "kind": "function",
      "name": "parse",
      "containment": [],
      "old_span": {"start": {"line": 3, "column": 1, "byte": 40}, "end": {"line": 9, "column": 2, "byte": 180}},
      "new_span": {"start": {"line": 3, "column": 1, "byte": 40}, "end": {"line": 10, "column": 2, "byte": 205}},
      "facets": {"body": true, "signature": false, "visibility": false, "attributes": false, "documentation": false},
      "other_text_changed": false,
      "possible_interface_change": false,
      "roles": ["production"],
      "changed_ranges": [{"side": "new", "start_line": 6, "end_line": 7}]
    }
  ],
  "dependency_changes": [
    {
      "record": "manifest",
      "old_manifest": {"utf8": "app/Cargo.toml"},
      "scope": "package",
      "table": "normal",
      "alias": "parser",
      "change": "removed",
      "old": {
        "package": "parser",
        "source_class": "path_internal",
        "locator": "parser",
        "internal_target": {"manifest": {"utf8": "parser/Cargo.toml"}, "package": "parser"},
        "optional": false,
        "default_features": true,
        "features": [],
        "workspace_inherited": false,
        "declared_fields": ["source"]
      },
      "old_location": {"start": {"line": 8, "column": 1, "byte": 142}}
    }
  ],
  "test_changes": [],
  "relationships": [
    {
      "origin": "cargo_declared",
      "side": "old",
      "from": {"type": "package", "package": "parser", "manifest": {"utf8": "parser/Cargo.toml"}},
      "to": {"type": "package", "package": "app", "manifest": {"utf8": "app/Cargo.toml"}},
      "via": [],
      "conditional": {"table": "normal", "optional": false}
    }
  ],
  "limits": [
    {"code": "cross_file_reference", "analysis": "source", "side": "both", "path": {"utf8": "parser/src/lib.rs"}},
    {"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}
  ],
  "diagnostics": []
}
```

There is no new-side relationship from `parser` to `app`; the old-side one
remains so a reviewer can see that `app` was a consumer before the change.
