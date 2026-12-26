---
name: change-detection
description: Expert knowledge for working on the change-detection package area — the `change-detection` library (`analyze`, `AnalysisRequest`, `Comparison`, the schema-version-1 `Report`) and the `change` CLI (`change-detection-cli`). Use when changing capture of the worktree/staged/commits sides, the config, Cargo, Rust source, or documentation analyzers, the impact join, report types or `change-report-v1.schema.json`, CLI rendering and exit codes, or this package's tests (`tests/l1/`, `test-fixtures`, `analyze_with_hooks`). For running `change` or calling the library from another repository, load `use-change-detection` instead.
---

# Change Detection

Change detection compares two captured sides of a Git repository and returns
one deterministic, advisory report: changed files, configuration keys, Rust
declarations, Cargo dependencies and tests, possible effects with their
origin, and every limit. This skill is for agents changing the package's own
source. The behavior is documented for readers in `change-detection/docs/`:

- [overview.md](../../../change-detection/docs/overview.md): modes, the
  pipeline, outcomes, the evidence model
- [cli.md](../../../change-detection/docs/cli.md): the `change` command
- [report.md](../../../change-detection/docs/report.md) and
  [change-report-v1.schema.json](../../../change-detection/docs/change-report-v1.schema.json):
  the wire contract. When they disagree, the schema is right.

Those pages are the current record; a behavior change updates them in the
same change (and `docs/use-skills/use-change-detection/` if what a caller
can do changes, then `just publish-skills`).

## Layout

| Path | Owns |
|---|---|
| `lib/src/lib.rs` | `analyze`, `AnalysisRequest`, `Comparison`, test-input fact types, and `assemble`, the join that routes each changed file to an analyzer and computes the outcome |
| `lib/src/report.rs` | Every serialized type, `SCHEMA_VERSION`, `ANALYZER_VERSION`, `IDENTITY_GENERATION`, `Report::normalize`, `Report::exit_code` |
| `lib/src/side.rs` | The `Snapshot` trait analyzers read through, `Findings` (limits + diagnostics), size bounds |
| `lib/src/capture.rs` (+ `capture/`) | Pinning both sides once; `identity.rs` (generation-1 digests), `rows.rs` (file rows, renames), `snapshot.rs` (sides and the shared blob cache), `worktree.rs` (anchored no-follow disk reads) |
| `lib/src/config.rs` (+ `config/`) | Strict TOML/JSON/YAML loaders into one `Value` tree, value diff, `ParseCache` |
| `lib/src/cargo.rs` (+ `cargo/`) | `CargoSide`: workspace membership (`workspace.rs`), declared vs effective deps (`deps.rs`), targets and literal module tree (`targets.rs`), `Cargo.lock` rows (`lock.rs`), locator sanitizing (`locator.rs`), field shape validators (`shape.rs`) |
| `lib/src/source.rs` (+ `source/`) | Rust facts from Tree Hugger (`facts.rs`), declaration pairing, facets, changed ranges, tests, file-local effects and limits (`compare.rs`), and forwarding observations (`compare/reexports.rs`) |
| `lib/src/documentation.rs` (+ `documentation/`) | `blast_radius` candidates; `frontmatter.rs` reads only the leading fenced block |
| `lib/src/impact.rs` | Side-local reverse Cargo dependents, declared `source-inputs`, test-input fact binding |
| `cli/src/args.rs` | Clap definition, `--json`/`--plain` conflict check across `repo`, mode mapping, `is_bare` |
| `cli/src/render.rs` | The one output adapter: JSON, plain, terminal text |
| `cli/src/main.rs` | Wiring, the bare-outside-a-repository help case, exit code |

Every module except `report` is private; the public surface is `lib.rs` plus
`report`.

## Neighbors

Three questions this package answers also have narrower answers elsewhere:
`sniff blast-radius` (documents whose `blast_radius` names a changed file),
`sniff repo package-dependencies` (the workspace graph), and
`hug functions --changed` (current declarations of changed files). What only
this package adds is the side-by-side comparison: declaration, test,
configuration-key, and Cargo-record changes, and the dependents of one
change. Check those tools before growing an analyzer here, and keep
`docs/overview.md`'s comparison table current when either side changes.

## Invariants

- **Side-bound facts.** Capture pins each side once; every analyzer reads
  entries and bytes only through that side's `Snapshot`, never the live
  checkout. A fact is computed from, and labeled with, the side it came
  from. Relationships are found per side, and old-side relationships are
  kept.
- **No raw values.** Reports carry keys, types, names, spans, and digests;
  never configuration values, source text, snippets, or parser/validator
  error text. Every report type is `deny_unknown_fields`, so adding such a
  field needs a schema change. CLI diagnostics render from fixed per-code
  messages and typed fields; repository strings go through
  `GitPath::display_escaped` and Prose escaping.
- **Deterministic output.** `Report::normalize` sorts and deduplicates
  every collection by its full `Ord`; identities never include clocks,
  absolute paths, or host names. Field and variant order in `report.rs` is
  therefore the sort order; changing it changes output.
- **Root- and host-dependent results are bound.** Only documentation parses
  content through `std::path::Path` and the repository root (Sniff normalizes
  rooted `blast_radius` entries against `repo_root` and interprets native
  separators and Windows drive prefixes). `match_documents` returns every
  rooted, backslash-bearing, or drive-prefixed entry with its interpreted
  repository target (`Option<String>`, `None` when rejected as invalid), and
  `assemble` recomputes `comparison_id` with
  `capture::bind_path_interpretation`; repositories with only portable
  slash-separated relative entries keep an unchanged, cross-host identity. A
  new analyzer that consults the root or any host context must be bound the
  same way.
- **No side effects.** No `git` subprocess, hook, filter, or repository code
  runs; nothing is written to the repository. Symbolic links are never
  followed and submodule contents are never opened.
- **Outcome downgrades.** `failed` when a side cannot be captured (no
  results). `partial` when a required read fails during capture or analysis
  (an error-severity `capture` diagnostic); `assemble` also drops
  `comparison_id`. A malformed input is a located diagnostic plus a limit
  and never changes the outcome. One analyzer's failure never suppresses
  another's results.
- **Versions.** Bump `ANALYZER_VERSION` for any change in what is reported,
  even when the JSON shape is unchanged; a shape change is a schema change.
- **One parse per distinct content.** `assemble` owns one request-scoped
  cache per parser: `config::ParseCache` (configuration diff, Cargo
  manifests, `Cargo.lock`), `source::RustCache` (Cargo module discovery on
  both sides and declaration comparison), and the digest cache in
  `documentation::match_documents`. A new reader of the same content takes
  the existing cache as an argument; never call `FileFacts::analyze` or a
  loader directly. The Rust cache retains trees only for captured blob
  digests eligible for detailed comparison. Placement-only entries keep
  the literal module projection and release the parsed tree. Detailed
  extraction runs when a changed-file comparison requests it. Caches hold
  content facts only; target and module context stays with the caller.
- **Test placements are side-local.** One lazy index per captured side walks
  each distinct ordinary or build-script root once. Compare consuming
  manifests, targets, and module paths before grouping test records. The
  nearest file owner is available for an unplaced candidate. Keep uncertainty
  scoped to the consuming manifest and preserve each route's cfg qualifiers
  for roles and limits. Candidate names and module paths use Rust identifier
  identity without the raw prefix. Declaration observations keep the written
  spelling.
- **Declared test inputs.** Cargo validates authored `source-inputs` against
  the declaring manifest directory and that side's regular file paths. The
  impact join applies the changed-path and internal-prompt filters, sharing the
  prompt predicate with supplied fact binding.
- **Markdown is header-only.** Capture reads every byte once for the Git
  oid and BLAKE3 digest, then keeps, and `Snapshot::read_header` returns, a
  `DocumentHeader` of `documentation::header_len` bytes (through the closing
  `---` line or the line repeating a near-miss `----` opener, nothing
  without a fence or with an unrepeated near-miss, the whole window when
  undecided) at any size; `complete` means `bytes` is the whole document.
  `header_len` is a structural byte scan that stops at the deciding line
  and parses no YAML; the closing-line search finds each line with one
  `memchr2` search that stops at the line's first CR or LF (one byte past
  a CR, to tell CRLF from a lone CR) and one bulk UTF-8 check, never per
  character, so each window byte is searched once. Never search for one
  terminator past an earlier, different one: the next line re-reads those
  bytes and an unclosed lone-CR header becomes quadratic. The
  near-miss decision belongs to `read_document` behind the per-digest
  cache, which reads a whole-kept document only through its
  `DocumentHeader::selected` prefix: the view carries the length selected
  when it was made, so no reader selects it again. `Parser::DocumentHeader`
  logs the bytes each scan examined, through the furthest byte any line
  search read (including the CRLF lookahead); `HeaderScan::searched` sums
  every search, which unit tests bound by the window length. Pinned blobs (HEAD, index, commits) use
  `DocumentHeader::of`/`of_vec`. Worktree bytes use `of_captured` (one
  `header_len` call), which also keeps a document within
  `MAX_DOCUMENT_HEADER_BYTES` whole when its prefix is empty. When Git
  names the oid, the worktree seeds the shared cache with the whole
  document and its selected view when kept (otherwise the prefix) and maps
  the path to `Source::Object`; a `Cached::Full` entry memoizes its view,
  and retaining the whole blob keeps a view already selected for its id; bytes unknown to Git use `of_unpinned`
  and `Source::Header`. `side::is_markdown_path` is the one predicate that
  capture retention, changed-row dispatch, and documentation matching
  share. The only full reader of a Markdown path is Cargo module discovery
  for a `#[path]` module, at the same `MAX_ANALYZED_FILE_BYTES` (8 MiB)
  limit as any file: `Snapshot::read` serves a cached whole document, then
  reloads a pinned blob, and is `TooLarge` past the limit or for worktree
  bytes Git does not have beyond the `MAX_DOCUMENT_HEADER_BYTES` capture
  bound. The documentation header has no such limit: it is read at any
  size. Before parsing a Markdown path as Rust, `cargo::targets::walk`
  applies `documentation::opens_closed_envelope` (the same `HeaderScan`
  envelope decision as `header_len`) to the full bytes, or to
  `read_header` when the full read is `TooLarge` or failed; a `---` or
  near-miss envelope closed within `MAX_DOCUMENT_HEADER_BYTES` (1 MiB plus
  4 KiB, the only bytes `HeaderScan` examines) ends that route with
  `module_path_unknown` on that side, so every mode and body length decides
  alike. A closer past the window is not recognized: the route follows the
  full read (`TooLarge` for disk-only worktree bytes past the capture
  bound, `analysis_limit_reached`; a pinned blob within 8 MiB parses as
  Rust), and the documentation reader separately reports its frontmatter
  size limit for a `---` opener. Never feed
  a fenced Markdown file to `RustCache::module_declarations`.
  Every other analyzer reads Markdown through `read_header`.
- **A named oid is not a readable object.** Worktree capture drops bytes
  only where no worktree reader needs them in full: a non-input path equal
  to HEAD (same oid and kind) keeps nothing; a non-input path that differs
  keeps `Kept::Local` bytes. Every kept form is seeded into the shared
  `ObjectCache` by oid (the id names exactly those bytes), so an `old` read
  of the same oid never touches the object store; only a side with no
  captured copy reports `object_missing`/`object_unreadable`.
- **Unreadable sides route per domain.** In `assemble`, a side over the size
  bound or with a failed read keeps its limit or diagnostic and feeds no
  analyzer. If its peer path is in the same domain the row is skipped (no
  one-sided diff); a peer in another domain is still analyzed alone and may
  label the row.
- **Size bounds** live in `side.rs` (8 MiB per file per side, 1 MiB
  frontmatter, 10,000 relationships per origin) and surface as
  `analysis_limit_reached`.
- **Advisory only.** Nothing here selects CI work or claims a test passed.

Upstream APIs this package relies on: Sniff's byte-native comparison inputs
and `parse_blast_radius_detailed` (see the `sniff` skill,
`remote-and-repository.md`) and Tree Hugger's
`SourceFile::from_identified_source`, `captured_rust_module_declarations`,
and `captured_rust_analysis` (see the `tree-hugger` skill, `api-reference.md`).

## Tests

Load the `rust-testing` skill before writing tests.

- Both crates set `autotests = false` and declare one `[[test]]` binary,
  `l1`, rooted at `tests/l1/main.rs`. A new file under `tests/` must be added
  as a `mod` there; `tests/l1/test_layout.rs` (the layout gate, from
  `test-toolkit`) fails on any test source no declared target reaches.
- Library integration tests (`lib/tests/l1/`): `analyze.rs` (every mode,
  schema-validated), `capture.rs` (capture boundaries; content a host cannot
  materialize is written straight into Git objects), `analysis.rs`
  (analyzer contracts), `robustness.rs` (the per-loader input matrix),
  `manifest_regions.rs` (dependency decisions with an unreadable manifest
  or dependency region, compared in both directions),
  `rename_routing.rs` (per-side rename domain routing and same-format
  malformed equality controls), `cargo_identity.rs` (side-local internal
  path-target checks shared by automatic membership and reverse edges),
  `test_identities.rs` (side-local test placements, exact renames, and
  uncertain Cargo context),
  `root_interpretation.rs` (the comparison identity across original,
  relocated, and bare copies, plus native backslash and drive-prefix
  `blast_radius` spellings and portable relative controls).
  `common.rs` holds the hermetic Git fixture and `assert_schema_valid`,
  which validates against `docs/change-report-v1.schema.json` (read with
  `include_str!`, so a schema edit schedules these tests).
- CLI tests (`cli/tests/l1/`): `cli.rs` (arguments, streams, exit codes) and
  `loaders.rs` (one valid and one invalid case per loader through the
  binary), each spawned with a hermetic Git environment.
- Unit tests sit beside modules as `<module>/tests.rs`.
- **Fixture cost.** On Windows each Git process costs about 40 ms idle and
  several times that in a package run, a large share of the time
  in a multi-case fixture. Start each case from a committed template with
  `Repo::duplicate` (a file copy, no Git), chain commit pairs in one
  repository when the comparison reads only commits, and use
  `Repo::commit_all`, which reads the new commit from the ref file.
- **Size-bound fixtures.** The bounds in `side.rs` are constants, so a test
  that crosses the 8 MiB file bound writes a 9 MiB file through Git. The
  workspace test profile optimizes the crates that hash and inflate those
  bytes (`blake3`, `sha1dc`, `zlib-rs`); do not add another such fixture.
  Extend an existing one, and keep one case per bound, not one per mode,
  file extension, and rename direction.
- The `test-fixtures` feature (enabled only through the self dev-dependency)
  exposes `change_detection::testing::{analyze_with_hooks, CaptureHooks}`.
  `CaptureHooks` injects worktree mutations after inventory
  (`after_inventory`), after one leaf's read (`after_read`), or read
  failures (`fail_reads`). Use it for `capture_changed`, `pin_changed`, and
  `capture_failed` cases; never sleep or race.
  `analyze_recording_parses` returns the report plus every parse
  (`Parser::{Rust, Config, Documentation}`) and the separate detailed Rust
  work (`Parser::RustAnalysis`) and Markdown prefix selection
  (`Parser::DocumentHeader`, the bytes each scan examined; capture work is
  logged only when it runs inline, below 256 items per step), each with the
  exact bytes. The
  `tests/l1/parse_sharing.rs` fixtures check the work done by the public
  pipeline and the report facts it establishes.

```sh
just -f change-detection/justfile test   # L1 for both crates
just -f change-detection/justfile lint
```
