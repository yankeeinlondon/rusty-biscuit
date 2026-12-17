# `hug` CLI Architecture

How the `hug` binary (`tree-hugger/cli/`) is wired: the full command and
flag table, the declaration-report modules, `--changed-files`/`--changed` and package
grouping. User-facing usage lives in
[Using the `hug` CLI](../../../tree-hugger/docs/cli.md) (canonical; the CLI
README is only an overview) and the declaration commands' contract in
[Symbol Reports](../../../tree-hugger/docs/symbol-reports.md). A change to a
command or flag updates `docs/cli.md`, not the README.

## Command and flag reference

| Command | Description |
|---------|-------------|
| `functions` | List functions and methods |
| `types` | List type definitions (struct, enum, class, interface, trait) |
| `symbols` | List all symbols |
| `imports` | List imported symbols |
| `classes` | List classes, structs, interfaces and traits with static/instance member partitioning (on `SymbolInfo::is_static`) |
| `refs <symbol>` / `refs --id <id>` | References to one declaration in its file and, through the package resolvers, its package (`--callers` / `--callees`); text or `--json` |
| `blast-radius [FILTER...]` | Changed declarations of the invocation's package against `--base` and their dependents; see [`blast-radius`](#blast-radius) |
| `lint` | Run lint and syntax diagnostics |
| `lint --deny <rule>` | Promote rule to error |
| `lint --warn <rule>` | Promote rule to warning |
| `lint --allow <rule>` | Demote rule to info |
| `lint --strict` | Promote all warnings to errors |
| `lint --experimental-semantics` | Enable experimental semantic rules |
| `god-files [DIR]` | Identify oversized source files ripe for refactoring |
| `god-files --high-risk` | Show only high-risk files |
| `cache path\|clear\|dump <file> [--language L]` | Database maintenance (`cli/src/cache_command.rs`, routed early in `main::run` before any discovery): print the path without opening, delete every row keeping the file, or print the stored analysis of the file's current bytes as JSON (read-only); failures print one located `error: cache …: <reason>` line (`cache clear: <db>`, `cache dump: <file>`, or `cache` for a path error) and exit 1 |
| `completions` | Generate shell completions (Bash, Zsh, Fish, PowerShell) |
| `<declaration cmd> --sort file\|name\|kind` | Order (default `file`: path, then position); only `functions`/`types`/`symbols`/`classes` accept it |
| `--json-full` | Complete per-file indexes (declaration commands only; symbol selectors rejected) |
| `<declaration cmd> --changed-files[=<base>]` | Narrow the file selection to Git-reported changed files (staged, unstaged, nonignored untracked, plus base vs `HEAD` differences; base is `head` (bare flag), `upstream`/`default` (merge base) or a ref compared tip to tip; conflicts with `--changed` and `--prelude`; an empty selection reports empty rather than `NoSourceFiles`; the flag and base never enter the cache key) |
| `<declaration cmd> --changed[=<base>]` | Select only declarations added or modified against the base (`change::compare_changes`); same bases; conflicts with `--changed-files`, `--prelude` and `--json-full`; context parents are shown, not counted; JSON adds `changes_by_id`, JSONL `change`; a side that cannot be compared is a per-file error |
| `--verbose` | Cache stats line (hits / partial / misses, parses, captures, diagnostics runs) and cache failures on stderr |
| `<declaration cmd> --jsonl` | One self-describing JSON envelope per selected record (`classes` lines add a `members` list) |
| `<declaration cmd> --count` / `--stats` | One integer line / counts by kind, visibility, language + doc coverage (`--stats --json` for the envelope) |
| `<declaration cmd> --format plain\|table` | Unstyled, unwrapped listing / one biscuit-terminal `Table` per file |
| `<declaration cmd> --format tsv\|markdown\|prose\|ctags` | UTF-8 export; ctags uses unsorted format-2 tags with numeric addresses and Hug kind/container fields, every field written raw (Neovim decodes no escapes; a Unix `\` file name stays literal); `ctags::Unsupported` skips controls, `!_` names, paths Neovim expands (`$x`, backtick, `[`, leading `~`) and `UnrepresentablePath` (a name on the scan-root route that is not valid Unicode, decided by `ctags::write_record` from the native record via `lossless_portable_relative`, never by searching for `�`) with a warning and exit 1 |
| `functions\|types\|symbols --tree` | Members nested under their container (by container ID) |
| `<declaration cmd> --signatures full\|short\|none` | Header as written / compact with `… +N` past four fields (default) / names only |
| `<declaration cmd>` selectors | `--file`/`--name`/`--exact`, `--kind`, `--scope`/`--all-scopes`, `--visibility`, `--exported`, `--in`, `--exclude-tests`/`--tests-only`, `--undocumented`, `--deprecated`, `--async`, `--returns`, `--param-type`, `--min-params` (AND across selectors, OR within one; smart-case names) |
| positional directory (`src/`) or `--file <dir>` | selects no files (`NoSourceFiles`): inputs are `ignore` override globs and a directory pattern does not whitelist its files; use `'src/**'` |

## Declaration reports

- **CLI declaration reports** (`cli/src/`: `declarations.rs` drives,
  `selection.rs`, `order.rs`, `report.rs`, `render.rs`, `classes.rs`, `scan.rs`,
  `prelude.rs`; `main.rs` only wires): `Declarations::query(format, &Selection)`
  is each command's fixed kind set ∩ `--kind`, the selectors as `SymbolQuery`
  predicates, and only the capabilities it shows (`classes` and `--tree` add
  containment; `--json`/`--jsonl` add `Flags` and `--stats` adds `Metrics`, all
  in `ReportFormat::capabilities`; no listing runs references, semantics, docs
  or diagnostics); `--json-full` asks `complete_index()` (every capability,
  flags and metrics included). `scan::in_file_order` runs
  `rayon::current_num_threads()` scoped worker threads inside a sliding window
  (`window_size()` = `4 × threads` files past the last *flushed* delivery; a
  panicking job is re-raised when its file is next; no worker outlives the call
  on any exit: a `StopOnDrop` guard, created inside the scope before any worker
  starts, stops the window before the scope joins, so a panicking delivery or
  failed spawn propagates instead of hanging
  (`scan::tests::a_panicking_delivery_is_propagated_without_waiting_on_workers`,
  deadline-bounded)) and delivers results in file order, handing each delivery a
  `scan::Flush` (every window, before waiting on an unarrived head, and last),
  so `--json` is byte-identical across thread counts and cold/warm. The JSON
  envelope is written piece by piece with `errors` always last; records are
  projected (`report::trim_record`: scan-root-relative `file_path` and
  stable-key file segment, no `declaration_text`/source text/attached comments;
  IDs untouched). `tree_hugger::portable_relative` (`lib/src/file/naming.rs`,
  re-exported by `report.rs`; its sibling `lossless_portable_relative` returns
  the same text or `None` when an emitted name was not valid Unicode, through
  one shared private `project`) is the one path projection (entries,
  `errors[].file`, records, the qualified-name prefix; the CLI query passes
  `scan_root`): files outside the root get `../` routes via
  `biscuit_file::PathIdentity`, retried with directories canonicalized (macOS
  `/var` vs `/private/var`), and keep their absolute portable path only when no
  route exists (another Windows drive/share); the key's file segment is parsed
  from the key itself (`{lang}::{file}::{Kind:?}::`), never matched against
  `source.file_path`, because prelude aliases are keyed by the prelude file but
  located at the target. The one renderer (`render::Renderer`, built from
  `RenderOptions`) is `Prose` items in `UnorderedList`s (and a `Table` for
  `--format table`); it wraps only when `RenderOptions::width` is set
  (`main::wrap_width`: stdout is a TTY or `CLICOLOR_FORCE`, width from a
  positive `COLUMNS` else detection; `--plain`/`--format plain`/redirected
  output never wrap), and every source-derived string goes through
  `render::literal` (control chars → `\u{..}`, then `Prose::escape_text`, which
  on its own passes ANSI CSI/OSC through) or `render::neutralized` for table
  text cells; labels come from `identity.keyword` only for
  Type/Variable/Field/Constant, else the kind. The listing, outline and
  `classes` routines write to a `render::Layout`
  (`heading`/`row`/`list`/`note`/`blank`), never to bytes: `TerminalLayout`
  renders each line, `prose::ProseLayout` writes the same markup unrendered
  (`--plain` drops style/link nodes parsed with `InlineProse::to_render_nodes`, never
  a `<` scan), and `markdown::MarkdownLayout` writes CommonMark (headings for
  package/group/file, nested items for rows/sections, hard-break doc lines,
  `**`/`*` kept, spans/links dropped, text nodes CommonMark-escaped);
  `declarations::write_listing`/`write_tree` take a `Presentation`, so Markdown
  and Prose share all buffering, grouping, ordering, ownership and class
  sections (`export_prose_markdown` checks parsed Markdown shapes and both
  Prose-vs-plain comparisons). Only TSV and ctags flatten
  (`export::flatten_selected`: `classes` containers and displayed members
  deduplicated by ID, then sorted once per file as one `--sort` sequence, never
  container blocks; `export_order` pins it). Terminal output streams: a delivery
  continues only by returning the `scan::Flushed` its `Flush` was consumed into
  (`Flush::apply`, or `Flush::nothing_written` for the scan-before-output tally
  and `refs`), so every path, failed files and `imports`/`lint` adapter failures
  included, flushes before the window advances (a closed pipe stops scheduling
  within one window;
  `report::failed_files_still_stop_imports_and_lint_at_a_failing_stdout`,
  `adapter_failures_still_stop_lint_at_a_failing_stdout`); writers map
  `FileOutcome<P>` on the worker into their per-file form (JSON entries/lines
  serialized there, `report::serialized`; one-file listing units pre-rendered
  into bytes by `FileListing::rendered` for the terminal and Prose layouts, not
  Markdown, whose layout carries blank-line state), so delivery only writes;
  `classes` writes per file, and `render::ListingStream` holds only the current
  unit (one file, written on arrival (`units_are_files`); one directory under
  `--group-by-module`; one package under flat `--sort name|kind` or `--prelude`)
  after `render::listing_order` reorders files by package, directory, path.
  Package sections are decided up front from `listing_order`'s package count
  (two or more packages in the scan, declarations or not), so nothing is held
  beyond the current unit; never reintroduce a layout decision that waits on
  later declarations, or a whole-scan accumulator ahead of the renderer.
  `write_json` flushes as asked too (`JsonReport::flush`), so a closed pipe is
  noticed even when no entry fills the buffer. Text `imports`/`lint` (`main.rs`)
  stream the same way: lint's clean-file suppression is decided up front from
  `files.len() > 1`, and an unavailable adapter is warned once, right before the
  first file it affected, after flushing earlier output; `--json` still collects
  one envelope (serialized by reference). `--prelude` analyzes the prelude and
  its targets with an every-kind query first and the scan reuses them via
  `SymbolQueryResult::narrowed` (one parse per file; the reuse map,
  `collect_files` output, `SourceFile::path()` and the CLI roots are all
  `file_identity` spellings, so relative/`..`/symlinked inputs never split reuse
  or the cache); prelude exports are synthetic records
  (`visibility.is_synthetic`/`is_reexported`, own ID from the prelude file).
  Every output branch that writes declaration records (`--json` files,
  `--json-full` `index.symbols`, terminal listings, `classes` containers and
  member sections) orders through `order::compare`/`sort_file_records`:
  extraction order is not source order (C emits a typedef's inner `struct`
  specifier before the alias, Go a receiver parameter before its method). A
  failed file is stderr + `errors` + exit 1; a broken pipe exits 0 quietly.
  User-facing contract: `tree-hugger/docs/symbol-reports.md` (`order.rs` points
  at it); update it with any change to kind sets, envelope, order or
  `--verbose`.
- **Command errors**: `main` only wraps `run() -> Result<(), TreeHuggerError>`;
  an `Err` prints `error: {render::neutralized(Display)}` and exits 1 (never
  the `Debug` dump `fn main() -> Result` would print, and no `source()`
  chain: `Io`'s `Display` already includes it). Clap usage errors keep 2;
  paths that call `process::exit` themselves are unaffected. Tests:
  `cli/tests/command_feedback.rs`.
- **`hug refs`** (`cli/src/refs.rs`, wired early in `main::run_refs`; user
  contract `tree-hugger/docs/references/hug-refs.md`): the first positional is
  the name (`NamePattern::exact`, matched with `SymbolQuery::matches`, so smart
  case and `file#`/qualified names behave as in the selectors), the rest are
  file filters; `--id` compares `record.id` exactly. It is two-phase: every file
  is analyzed for its declarations over every kind and scope (locals included),
  through `scan::Analyzer::analyze_retaining`
  (`SymbolCache::query_retaining`/`SourceFile::query_retaining` give the
  `SourceFile` back, its text moved, never copied), so only a matching file
  keeps its bytes (`refs::Phased::Read`); then only the one declaring file gets
  `Capability::Occurrences`, from those same bytes (occurrence resolution is
  file-local; another scanned file gains occurrences only if the package
  search selects it as a candidate). A one-file scan asks for Occurrences in phase 1 and
  reuses that result (`refs::Phased::Analyzed`), so its cost and `--verbose`
  counts match a single analysis. `refs::Selection` holds one `MatchedFile`
  (state + first record) per matching file and a lightweight `Candidate` (file
  position, location, label, qualified name, ID) per match; `Phased` is
  deliberately not `Clone`, the unique file's state is moved into the evidence
  phase, and the reported record is looked up there by ID (`refs::tests` pins
  one state per matching file for 40/80 matches). It decides before writing:
  several matches → stderr list (location, label, qualified name, ID) and exit 1
  with empty stdout; none → empty report. Incoming = `Scoped` rows with
  `target.id` == ID, plus a separate `name_only_suggestions` group (`NameOnly`
  whose candidates hold the ID); callees = `Call`s whose `owner.id` is the ID,
  every confidence, with `absent_id` (`import` iff the target name is in the
  record's `relations.dependencies`, which are exactly its bound imports by
  local name). Owner/candidate `qualified_name`s are re-prefixed from the
  result's records for presentation only. Every serialized owner (`Row`,
  `ResolvedRow`, `CoverageRow`) is a `refs::OwnerMeta`: the `SymbolRef`
  flattened plus `is_test`/`is_runnable_test`, read from the file's records
  (the evidence query requests `Capability::Flags`) or from the package
  search's `DependentOwner`; `Row`/`CoverageRow` take the owner out of the
  flattened `Occurrence`/`ReferenceCoverage` so it serializes in place.
  Targets and candidates stay plain `SymbolRef`s. Report version 2
  (`REFS_REPORT_SCHEMA_VERSION`) adds package scope: for every match,
  `refs::search_package` discovers
  `PackageScope` from the declaring file's directory (bounded by the nearest
  `.git`, else the scan root, never the cwd), captures a
  `PackageInventory` that reuses the match's bytes, and asks
  `package_references` (depth 1) for Resolved dependents from other files
  (incoming; the declaring file's own `Established` sites, whatever their
  evidence kind — field uses, typed method calls, written paths, relations —
  go to the match's `resolved` through `attach_own_resolved`, skipping spans
  already in `occurrences` or `resolved` and dropping their suggestions; a
  span already in `occurrences` instead gives that row the search's `owner`
  and `owner_span` when the owner IDs differ (the `search::attribute`
  owner of a bodiless declaration's or impl header's site), so own-file
  groups match blast radius while the extracted `Occurrence` keeps its own;
  the library's `relation_spans` places every relation site at the
  terminal name the source writes for the base, so refs needs no guard of its own; `--callers`
  keeps only `Call` sites) or `package_targets` for the callee rows' `resolved_target`.
  Both fill `PackageEvidence`'s coverage (`limits`, `limited_files`,
  `inaccessible`, `config_limits`), rendered as JSON `coverage` through
  `blast_radius`'s `LimitedFileMeta`/`InaccessibleMeta`/`ConfigLimitMeta`
  and in text by the shared `blast_radius::write_coverage` after the rows
  of every direction. `blast-radius --jsonl` repeats the envelope's
  `CoverageMeta` on each line.
  Name-only package dependents are never shown (`hug refs` lists only proven
  rows). Every language has a resolver, so every match is searched. A Directory
  scope is re-rooted at the bound, so a manifest-less package is the whole
  checkout. The envelope adds `scope` (`blast_radius::ScopeMeta`, shared
  with `blast-radius`) and `coverage`; other files in `files` carry
  `resolved` rows and an empty `coverage`. A callee row with
  `resolved_target` drops its file-local explanation in text. `--verbose`
  prints the selection's `CacheStats::summary` before the search and a
  separate `package search:` line (a `work_counters` delta) after it, so
  the selection's pinned counts are unaffected; the resolvers re-parse each
  family file per run (facts are never stored). `DiscoveryArgs` (`--exclude-files`,
  `--language`, `--no-cache`) is shared with `ScanOptions`; `refs` takes no
  `SelectionArgs`/`ReportArgs`, so clap rejects `--kind`, `--format`, `--jsonl`,
  …; `--json-full` is rejected in `run_refs`. Text reuses `Renderer::{line,
  list, link, declaration}` and `render::label`. Tests:
  `cli/tests/symbols/refs.rs`, `level2_declarations::check_refs`.
- **Output modes** (`cli/src/output.rs`, `stats.rs`):
  `output::resolve(GivenOutput)` is the one place the "exactly one mode" rule
  lives (`--stats` composes with `--json` or a `--format`;
  `--sort`/`--signatures`/`--tree` reject `--stats`; `--tree` is for the
  terminal, Markdown and Prose, and not on `classes`); `main` maps the
  `OutputMode` to `declarations::ReportFormat`. `--sort` is `Option<SortOrder>`
  so "given" is detectable. `declarations::selected_records` is the one
  projection the JSON formats and the table share (classes: containers sorted,
  `displayed_members` trimmed); `write_json_lines`, `write_table`, `write_tree`
  stream per file in path order (not `listing_order`), `write_tally` holds only
  counters (`classes` counts containers). `selected_records` trims records
  (`trim_record`), so their `file_path` is a scan-root-relative *display*
  projection that replaces names that are not valid Unicode: never turn one into
  a file. Writers whose output must lead back to the declaration (ctags, the
  table's OSC 8 Location link) take `native_selected_records` (same records and
  order, untrimmed) and project or link the native path themselves
  (`reports::table_location_links_resolve_against_the_scan_root`,
  `symbols::export_ctags_paths`). `render::Outline` nests by
  `relations.container` ID, falling back to `identity.container_name` (a type
  declared in another file) for a marked `[in …]` heading that is never a record
  (an unlinked member is headed by its in-file owner path when that qualifies
  the name further, `[in other::W]`, so distinct external owners never share a
  heading); it reattaches anything a containment cycle would orphan. Type rows
  (`is_type()` kinds only, never a method or `[in …]` heading) end with `extends
  A; implements B; unclassified bases C` from `relations` as written
  (`Renderer::declared_bases`); under `--signatures full` a list the header
  already writes is dropped by `header_writes(record, list, base)`, an exact
  per-source rule (a Rust type's `implements` comes from impls, Go `extends`
  from interface bodies), never a text search (`struct W<T: Display>` + `impl
  Display for W` must still show it); a new language whose bases are not read
  from the header updates that match (`outline.rs` tests). `stats::Stats` keys
  are the records' serde spellings (`Function`, `Public`, `Rust`); synthetic
  exports count in the maps and apart from doc coverage. Tests:
  `cli/tests/symbols/reports.rs`, `outline.rs` (bases on type rows), goldens
  `symbols.{table,tree,stats,jsonl}`, `symbols-stats.json`,
  `symbols-signatures-full.plain` (`--format plain` shares `symbols.plain`); any
  test forcing color must pin `COLUMNS` (forced color wraps at the detected
  width).
- **CLI filters**: `hug <subcommand> <filter...>` with all-files default scan
  for symbol commands. A pathless scan honors `.gitignore` and skips test-data
  dirs by default (`**/fixtures/**`, `**/__fixtures__/**`, `**/snapshots/**`,
  `**/testdata/**`); an explicit path/glob re-includes a targeted file. `lint`
  scans hide clean files (single-file lint still shows `(no diagnostics)`).
- **Record selectors are one path** (`cli/src/selection.rs`): `SelectionArgs`
  (flattened into the declaration and `classes` args; `TargetArgs` =
  `--file`/`--name`/`--exact`, also on `imports`) resolves to a `Selection`,
  which becomes library predicates; the CLI keeps no name matcher of its own
  (positional names and `--exclude-symbols` are `NamePattern`s;
  `normalize_symbol_glob`/`matches_symbol_filters` are gone). Records are
  filtered by the library after the cache (`SymbolQueryResult::finish`); only
  `--prelude` is applied in `declarations::prepare` (its synthetic exports run
  `query.selects`/`query.matches` there). `symbols` defaults to `Item`+`Member`
  scopes (`SYMBOLS_DEFAULT_SCOPES`); other commands every scope. `classes` uses
  `classes::ClassSelection`: an analysis query with no predicates (container
  kinds ∪ member kinds, capabilities of both filters), identity predicates +
  `--kind` on containers, `--in` as the container's own name, shape predicates
  on members (fields hidden when one is given); `--static-only` conflicts with
  `--instance-only`. `imports` filters `index.imports` with `ImportSelection`
  (name, alias, original's last segment, or the whole original for a qualified
  pattern); positional tokens stay files. `--file` values: globs and unresolved
  values join the walker inputs, a `FileReference` that resolves to a file is an
  explicit target (`scanner::collect_selected_files`: bypasses
  `.gitignore`/fixture exclusions, not `--exclude-files`; never widens the
  scan). A bare `rs` is a name, not a file filter (`is_file_filter_token` needs
  a path, glob or `x.rs`). `--json-full` rejects every record selector
  (`SelectionArgs::given_flags`). Tests: `cli/tests/symbols/filters.rs`; tests
  that need locals from `symbols` pass `--all-scopes`.

## Changed-file declaration selection

```bash
hug functions --changed-files
hug functions --changed-files=upstream
hug symbols --changed-files=main
hug symbols --changed-files --file 'src/**'
hug --json-full symbols --changed-files
```

`ChangedArgs` (main.rs) holds both flags; `ChangedArgs::request` builds one
`changed::ChangedRequest { flag: ChangedFlag, base: Option<String> }`, and
every message (parser, ownership, Git failure) is spelled with the flag the
user gave. `ChangedRequest::base` maps through sniff's
`ChangedBase::from_token`: bare flag = `Omitted`, lowercase
`head`/`upstream`/`default` = keywords, anything else (uppercase `HEAD`
included) = `Reference`. `upstream`/`default` use sniff's merge-base
resolution; `failure()` appends `{flag}=default` for `NoUpstream` and
`{flag}=<ref>` for the other merge-base errors. Bare/`head` select
uncommitted changes only; `=main` adds local main-tip vs HEAD-tip
differences directly. Nothing is fetched. It
reports whole files' current on-disk content, even when staging and working
edits cancel. Git-reported regular-file/symlink replacements also select the
current file; default walks still exclude symlinks, while explicit selectors
retain their normal symlink resolution. Keep the bare flag (`base: None` →
`ChangedBase::Omitted`) and `head` distinct from explicit `HEAD`: only they
tolerate unborn HEAD (empty base) without resolving a ref.

`cli/src/changed.rs` delegates to the library:
`tree_hugger::package::checkout::ChangedCheckout::preflight(cwd, base,
StatusPolicy::FileOnly)` discovers through Sniff from the invocation directory
and uses the active worktree root, and `present_owned_files()` drops absent
candidates and runs the ownership walk below (moved intact into
`lib/src/package/checkout.rs`). The CLI only rebuilds its flag-spelled messages
from the typed `ChangeRequestError` (`failure`), and matches native
`file_identity` values (`ChangedFiles::contains_identity`: scanner output
is already an identity, so membership resolves no path). `main.rs` validates Git
before ordinary file
selection, intersects before analysis/cache lookup, and treats only
`NoSourceFiles` as empty under this flag. Never feed Git paths into explicit
selectors: package scope, ignores, fixtures, forced language and exclusions
must retain their ordinary behavior. Explicit files outside a package must
still belong to the active checkout; guard each changed candidate alias hop and
resolved ancestor against external roots and nested `.git` files/directories
before inserting its canonical identity. Inspect traversal components before
`..` cancels visited directories; resolve aliases before applying subsequent
parents. Ordinary same-checkout parents remain eligible, while an alias through
`inner/../clean.rs` cannot hide a nested marker. Do not discover a second
repository
or scan submodules; ownership I/O failures are errors, not empty reports.

Empty selections succeed in every format (text `(no symbols)`, classes
terminal/plain outlines empty; no JSON Lines; count 0; empty files/indexes and
errors in JSON). Invalid Git state and conflicts anywhere fail before any
report, with exit 1. Truncated indexes produce repository/index context and
empty
stdout before source/cache analysis; absent and valid empty indexes remain
allowed.
`changed::index_corruption` checks every prefix on main and linked
administrative indexes through the library preflight for both base variants
and one `hug` run, and every command, base variant, and report mode at one
prefix. Syntax errors and
`--prelude` conflicts exit 2.
Changed flags/references never enter cache keys. The L1 tests in the
`changed` target (`tests/changed/main.rs` declares each module) cover CLI
selection, errors, empty output, public help and repeated warm cache hits;
use `just test --test changed`. User-facing details and the flow diagram
live in [Symbol
Reports](../../../tree-hugger/docs/symbol-reports/changed-files.md).

### `--changed` (declaration selection)

`ChangedRequest::selects_declarations()` routes the request. `main.rs` builds
`changed_set` only in file mode. Under `--changed`, the declarations branch
calls `changed::compare(request, cwd, selection, cache, include_locals)`
(→ `tree_hugger::change::compare_changes`, errors through `failure()`,
exit 1). It then keeps only `files` that `ChangeSelection::contains_file`
names. `change_selection.rs` indexes the `ChangeReport` by scan-root-relative
current path. It keeps Added and Modified changes as `ChangeMeta`
(`kind`, `classes`, base/current `SideMeta`). It turns `ChangeFileError`s
into `base_unanalyzable`/`current_unanalyzable` report errors, which go to
stderr first. It also retains each compared current `SourceFile`, so the
worker analyzes exactly the bytes that were compared
(`Analyzer::analyze_source`) and does not read the file again.
`DeclarationScan::prepare` filters records to changed IDs.
`classes::retain_changed` keeps containers of changed members as
`context_only` (field lists dropped). Tallies count changed declarations and
non-context containers. JSON adds `FileEntry.changes_by_id`; JSONL adds
`JsonLine.change`. `--json-full` rejects `--changed` through
`record_selector_flags`. Tests: `cli/tests/changed/declarations.rs`.

## `blast-radius`

`main::run` routes `Command::BlastRadius` to `run_blast_radius` before the
declaration paths. It rejects every argument error with exit 2 before any
repository is read (`--json-full`, two of `--json`/`--jsonl`/`--count`,
`--class formatting` without `--include formatting-changes`,
`--include name-only` or `--include name-only-test-paths` with
`--count`/`--no-dependents`; the empty
`--base=` in the `blast_base` value parser), then builds one
`tree_hugger::BlastRadiusRequest` and calls the library. The base goes
through `changed::ChangedRequest::new(ChangedFlag::BlastBase, base)`, so
Git failures are spelled `--base=<token>` (bare: `blast-radius`) by
`changed::failure`, exit 1 with empty stdout. Positional filters go through
`classify_filters` as for `symbols`; the record predicates become the
request's `SymbolQuery` (`Declarations::Symbols.query`), and
`has_declaration_selectors` is any record flag, positional name,
`--exported` or `--exclude-symbols`. `--count` and `--no-dependents` both
map to `DependentSearch::Skip`; `--depth N` (`NonZeroUsize`, default 1)
is rejected with either of them (exit 2). `IncludeArg::NameOnlyTestPaths`
sets `DependentSearch::Search::include_name_only_test_paths`, which changes
only the test lists.

The library owns every decision: `lib/src/blast_radius/mod.rs`
(`blast_radius`: scope, `compare_changes`, filtering, seeds) and
`lib/src/package/references/` (`inventory.rs`: `PackageScope::discover`,
nested-package/checkout boundaries, `PackageInventory::capture`;
`config.rs`: `PackageConfig`, the scope root's raw `Cargo.toml`,
`package.json`, `tsconfig.json`/`jsconfig.json`, `pyproject.toml`, `go.mod`,
`go.work` (also the nearest one above the root, up to the checkout root, on
both sides: `read_live`, `inventory.rs::capture_base_go_work`) and
`Package.swift`. An inherited Cargo edition adds its workspace manifest
from the same captured checkout. `rust/crates.rs` selects roots separately
for each side. Within a target kind, declared names and paths claim roots
before source availability is checked. Conventional candidate paths can
participate in selection without entering the source inventory. Competing
inferred paths limit the route. An unmounted source stays eligible for
file-local analysis and can still gain a position through an authored `mod`. The build
setting selects a separate crate root. Each `CrateRoot` takes its target
edition or the effective package edition for import and leading-root
anchors and implicit preludes. A captured source may have multiple graph
positions within or across crates. The graph tracks child file directories
separately from logical module positions. Top-level literal attributes
start from the file directory, and nested literal attributes start from
the enclosing inline directory. An unknown directory limits file loads
that depend on it while preserving authored inline declarations. Captured
files reached through literal conditional alternatives remain possible
placements for source-site coverage and member fallback. Traversal limits
external ancestry cycles, repeated placements, and directory alternatives per crate. Name lookup
compares logical module identities within a placement. Package reports
compare authored declaration identities across placements and verify
the agreeing routes before choosing one to display. Exhaustive sets of
competing targets limit evidence only for relevant current or pinned seeds.
Impl members retain the placement for each concrete owner. A placement's
nearest gated module applies before member precedence, including for
constructor return-type lookup. The impl's nearest lexical gate also
applies when the caller does not share it. Block-local modules contribute
possible member alternatives even when their namespace is unmodeled.
An unexpanded type alias in an impl header leaves the self type unplaced.
The authored member, package trait default, standard trait, and opaque
dereference fallbacks share that placement decision. A renamed import can
still resolve to a nominal self type. The caller and receiver crates supply
standard impl possibilities for recognized aliases. A mounted impl whose
self type is entirely unknown can keep dereference possible across crates.
`MemberLookup` retains candidates from the same trait when an earlier dot
receiver layer or different trait arguments could select a distinct impl.
The standard fallback distinguishes the selected authored member's impl
from other placed impls and derives. A placed iterator trait or
`Ord` impl can also supply library impls through the written receiver's
compatible layers. Dot lookup ranks those receiver candidates before
discarding the selected impl from nominal fallthrough. The first
underlying receiver position and qualified calls keep their usual
precedence. An outer reference or identified
standard pointer proves incompatibility with a nominal qualified owner
without expanding the inner aliased type.
The file-local occurrence pass leaves a qualified call outside the
member's lexical gate open to the package lookup and admits competing in-file
impl members as candidates. A caller inside the gate can keep its scoped ID.
The graph tracks
authored trait impls hidden by cut module edges per crate, so dot and
qualified member fallback account for omitted defaults;
each crate root also keeps the Cargo targets built from it
(`crates::TargetDescriptor`, Cargo's defaults applied; targets sharing a
root file share one crate and its nodes, so ordinary resolution is
unchanged) and `Graph::limited_mounts`, the per-crate routes into a file
that no node follows (competing or recursive declarations, conditional
paths). `rust/placement.rs` places a runnable test by module node and
target (`PlacementKey`), naming it from the declared module names, never
file names, and printing raw identifiers as rustc does for the target's
edition; an unfollowed route is an unresolved placement beside the known
ones, never a guessed name. It also builds the nextest filter and its
escaping. `PackageResolver::resolve_scoped` returns the ordinary `Lookup`
unchanged plus `PlacedEdge`s: inside a `rust.rs::scoped` lookup, `across`
also resolves every definite context of the site (even where the ordinary
answer is limited) and `conclude` records each answer's endpoint module in
a thread-local slot, or that the context's own answer is `Missing`
(`LookupResult::absent`). A same-crate edge stays inside each target; only a
crate-name binding crosses into the library's targets (tests:
`rust/placement/tests.rs`, oracle `tests/l1/runnable_nextest.rs`).
`PlacementKey`s are per resolver; `placement_identity` gives the
checkout-independent `PlacementIdentity` (target kind, name, root, and the
declared name and file of each module from the root, plus `FileFacts::twin`
— written attributes and same-attribute ordinal — only where the parent
declares that name more than once). Never put a file-wide index
(`ModNode.local`, `module_at`) into anything compared or looked up across
checkouts: `across` maps a current site's module to the base input by
`FileFacts::inline_route`/`module_by_route`, and `uses` maps a base module
to an overlay's facts the same way.
`search.rs::settle_lookup` fills a site's `Captured` placement evidence
beside, never into, the ordinary answer: pairs that bind the seed, contexts
bound to another declaration (`excluded`, dropped from the name-only
candidates), and, for a removed seed, `removed_pairs`: a current context
proven absent (`Side::trusted_absence`) pairs as `(using, None)` only when
the base side's own scoped lookup proves the removed ID in a context of
equal identity; otherwise it is an `UnprovenModuleRoute` unresolved
context. A context whose own answer decides nothing (`ContextAnswer::Undecided`
in `rust.rs::across`, surfaced as `LookupResult::undecided`, or an edge the
side does not trust) is `TrustedPlacements::undecided`; beside any pair (or
removed-route unresolved context) it becomes `SiteTests::uncertain`, for
live and removed seeds alike: a name-only candidate in its own placement
while `SiteTests::tier` is the pairs' proven tier. Tier is per placement,
never per site: `test_walk.rs::admissible` yields `(Place, Tier)` (pairs at
the site's tier, `uncertain` or a name-only site's contexts at `NameOnly`,
minus `excluded`), and `advance` gives each new state its own path tier and
`dangling` flag. Without the opt-in, a non-terminal site drops its
`NameOnly` places and counts once under `unfollowed` if it dropped any.
The route-specific unresolved contexts (removed routes that changed, a
proof without pairs) are kept apart in `SiteTests::route_unresolved` (and
also in the union `SiteTests::unresolved`, which adds the file's
graph-level contexts from `unresolved_for`: limited mounts,
`IncompleteModuleGraph`).
`test_walk.rs::counted_unresolved` counts a site under
`unresolved_placement_sites` for any context when it is followed nowhere,
for its `route_unresolved` alone while it follows proven pairs (a direct
runnable test is then also listed unplaced once per route context; its own
unresolved placements come from `settle_level`), and never when it is
followed into its unplaced source.
`site_tests` never widens a proven site without pairs to its
targets: its contexts are unresolved instead, and `test_walk.rs` marks a
level-1 step `dangling` from the site's test tier (tests:
`tests/l1/blast_radius_test_placements.rs`);
`resolver.rs`: the `PackageResolver` contract (`Lookup`, `ResolutionLimit`,
`RouteStep`; `ResolverFamily::of` is total:
every language has a family); one resolver module per family, built per
search and side, nothing persisted: `rust.rs`, `ecma.rs`, `python.rs`,
`go.rs`, `swift.rs`, `scala.rs`, `c.rs` (the `Native` family, C and C++;
C++ rules in `cpp.rs`), `java.rs` (its `java/namespaces.rs` is shared by
`csharp.rs` and `php.rs`), `perl.rs`, `lua.rs` and `shell.rs` (the `Shell`
family, Bash and Zsh; anchor forms in `bash.rs`/`zsh.rs`), each with a
`<family>/facts.rs` tree-sitter fact pass; `search.rs`: `Side`, candidate selection (relation targets are identified by `terminal_name`, the source text at their `source_span`, never by the whole written clause, and match the seed name, `exposed_names` and the same local import/`module_locals` aliases as occurrences; an unproven alias relation is dropped like an unproven alias occurrence), each ordinary relation uses its recorded terminal `source_span`. Rust positive impls use `FileFacts::impl_clauses` instead. The facts are read from the concrete header, including block-scoped and empty impls, and are sorted by trait token. `resolve_impl_path` resolves the written trait in current and base scopes. `impl_owner` uses the current self path and requires a type in the same file. On an unavailable module route, the file-local relation resolver can prove a concrete owner from that file's captured syntax. The compiler-facing record summary and member containment take their existing file-local path. Same-file refs merge the clause owner's attribution and whole written target into any existing occurrence at the terminal span. Callers excludes relation rows (tests: `tests/l1/resolution_rust_self_types.rs`). Rust binding facts and lookups use the common name identity key, while evidence takes written spelling from each source site. Rust path heads use the type parameters visible in `SiteScope` from `FileFacts`. Block lookup walks enclosing scopes from the inside out, tracking the namespaces still available and letting each scope's named bindings shadow its globs. A block import's qualifier gets its own `SiteScope`; endpoint lookup memoizes stable answers and tracks active cycles. An expansion-time glob qualifier still competes with distinct outer bindings. A conditional candidate leaves lower ranks available. `RustResolver::binding` selects an unconditional route to a shared identity and reports `ConditionalDeclaration` for distinct alternatives. Qualified steps and glob endpoints pass their condition to the candidates they supply. Written receiver lookup checks a binding’s visibility at the use and compares conditional locals, parameters and field types before proving a member. Rust shares its `let`, loop, conditional-pattern and item boundaries with the file-local scope reader. A bare pattern can refer to a package constant, unit struct or unit variant. A surviving local supplies `Lookup::Local`, which stops `settle_lookup` before its pinned-base `Missing` branch. Rust’s path candidates retain each recognized standard pointer’s identity across imports, re-exports and conditional alternatives. `members::Receiver` retains the outer layers of the written type. An explicit `*` removes one layer. Fields walk the proven automatic dereferences. A possible custom dereference limits conditional direct methods and value fields before a declaration ID or intermediate field type can be used. Qualified calls and literal or pattern fields select their written owner. Impl members retain each module placement and its trait identity. Dot, qualified and constructor lookup check inherent member visibility or scoped trait identity before choosing a candidate. Dot calls check the written receiver and its automatic borrows at each dereference. An immediate eligible inherent match takes precedence. A later candidate or a missing method checks indexed trait impls, built-in derives, and scoped extension imports; the same rule limits current and historical proof. A written package type with no binding remains `Res::Unbound` through member lookup, so `Side::trusted` can apply source completeness before historical settlement. `self` reads the actual receiver parameter, while `Self` names the enclosing impl’s type. The lexical occurrence pass retries its search without a gated binding before granting `Scoped`, so the file-local report cannot bypass a viable fallback. Scala uses the clauses' enclosing scope ranges and applies import precedence and nesting together. Distinct outer named and inner wildcard bindings are ambiguous. Imports, exports, direct clause evidence, and re-export aliases resolve qualifiers at the authored statement using per-query endpoint memoization. An inner block import can shadow a parameter, and an unqualified call in the value namespace can reach a same-named function or tuple constructor. Receiver annotations, field types, constructor qualifiers and results, and the impl-member index all use that lookup. `members::let_type` types `let k = T::f()` only when `f`'s declared return type is `Self` or its own declaration scope resolves it to `T`. For a removed seed, the current use's imports can overlay the base model. The constructor result and chained field types still read their declaration's pinned facts. `qualifies_proven_clause` drops a name-only occurrence that is the qualifier of a clause proven at its terminal name (the first `Shape` of `Shape.Shape`); `resolver::written_path` strips comments and whitespace from a clause for the adapters that parse its text (Ecma, Python).), `attribute` (an occurrence's owner record; an ownerless occurrence in the whole-file region goes to `enclosing_declaration`, the innermost non-`Local`, non-module/namespace record whose `declaration_span` encloses it: field and variant types, property annotations, alias right-hand sides, bodiless signatures. Variable/constant records span their name only, so their initializers stay file-level; closures and ownership-unknown initializer regions keep their region; occurrence owners themselves are unchanged), `relation_lookup` (a `resolve_relation` answer of `Limited(UnsupportedForm)`, the trait default Go, Scala and Swift keep, defers to `resolve` of the `written_occurrence` at the relation span, so the site keeps its relation kind and owner and the same-span occurrence dedups into it; Ecma's `resolve_relation` proves a two-segment `ns.A` as `member(Receiver::Identifier(ns))`, and its references queries capture the member of `extends ns.A` as `@reference.member`), `settle_lookup`
(Unique-to-seed → Proven, other Unique or Missing → excluded, Limited →
name-only with `limit`; a removed seed's Missing retries the base side →
`dangling`; Rust retains outside endpoints and namespace-specific prelude
bindings through ordinary paths, macro arguments, relations, and written
receivers. A definite outside path is excluded for a live seed. For a
removed seed the pinned route can exclude an unrelated site and an outside
current lookup can only produce limited evidence. Dot and qualified member
lookups share an outside trait check. Both use the same export table for
the crate's implicit standard prelude and the edition named by an
authored prelude glob. A blanket conversion competes only where its
trait is visible. These decisions are rebuilt per side from Cargo
configuration, independent of stored occurrences.
Every lookup runs through `Side::judged`, which wraps a
resolver whose `records_consulted()` is true (Ecma, Python) in
`resolver::consulting` (a thread-local set that `resolver::consult(path)`
fills from `EcmaResolver::export_step`/`member_of` and Python's
`Walk::facts`/`kinds`) and passes the set to `Side::trusted`. `trusted`
turns Missing into `incomplete_sources` when the family's `ModelCoverage`
is `Unavailable`, or `Recovered` and either the resolver recorded nothing
or the using file or a consulted file is in `Side::recovered`; a cross-file
Unique when the coverage is `Unavailable`, or `Recovered` and
`route_isolates` rejects it (glob step, empty route, Rust associated item,
or any family other than Ecma/Python/Rust); and any Unique whose using
file, target file, `RouteStep` path or consulted file is in
`Side::recovered`. `Side::recovered` (and `Side::damaged`, reported as
`limited_files` on the current side and by `package_targets`; base files
only limit the evidence) is filled while `Side::build` reads the model:
every source whose `FileSymbolIndex::parsed_with_recovery` (the root's
`has_error`, stored in the Items section) holds or whose re-export report
has a `ParseError`/`GrammarGap` limit, plus search candidates of another
family whose occurrence analysis has the fact. `Side::parsed_with_recovery`
is a set lookup and never analyzes a file, so judging a target, hop or
consulted file loads no occurrences (`WorkCounters::package_occurrence_loads`
counts the package search's occurrence analyses); `file_targets` refuses a
recovered selected file before loading it, tiers, exclusions, the `NAME_ONLY_LIST_LIMIT` threshold;
`mod.rs`: `package_references`, the breadth-first `deepen` walk,
`package_targets`, and the crate-private `package_references_with_tests`
that `blast_radius` calls: it runs the ordinary walk first, filling a
per-invocation `SearchMemo` keyed by searched declaration, then
`test_walk.rs::walk`, so a test-only search (and a recovered file it
discovers) can never change the ordinary report. `test_walk.rs` (read its
module doc) is a per-change breadth-first walk over (declaration,
`PlacementKey`) states over the raw `SiteTests` facts that `search.rs`
keeps before ordinary consolidation; it batches every declaration a level
needs that the memo lacks into one `search_level` call, selects
`is_runnable_test` owners (`select`: `changed_test` > `reference_path` >
`file_fallback` per declaration and placement), gives ownerless sites the
enclosing callable (`search.rs::test_owner`) or a same-file fallback, and
counts the `TestDiscoveryCoverage` limits; `order` is the report order.
Public report types live in `lib/src/blast_radius/tests_report.rs`. The base side is
`PackageInventory::capture_base` over `ChangeReport::base_tree`, built only
when a searched change is a removal (`base_inventory_walks`,
`base_source_reads`). Both inventories take `ChangeReport::captured`
(every side the comparison read, kept or not), so no changed source is
read twice (`inventory_source_reads`); `capture` hands a listed root
configuration file's outcome (bytes or read failure) to
`PackageConfig::read_live_with`, so `Package.swift` is one snapshot for
source and resolver (`live_config_reads` counts only unlisted configuration),
and `classify_package_root` reads only `Cargo.toml`/`package.json`
(`manifest_reads`). Candidate files come from one
`SymbolCache::indexed_name_matches` lookup per level (the store's use-name
and import indexes, read together), judged by `LanguageSeeds::eligible`:
a file names a seed, or it is a JS/TS file using `require` (or whose text
writes `import(`, which no index records; `ecma::writes_dynamic_import`)
whose text spells a seed name, since a local destructured from a loaded
module has no import record (the resolver's `PackageResolver::module_locals` then names those
locals and their members, `None` for a computed key, which aliases every seed, so `collect_sites` and `file_targets` look up
uses the file's scoping binds locally). The same rule judges a freshly
analyzed file's occurrence and import names. Every candidate is judged in
inventory order before `FileEvidence` indexes each eligible clean file's
evidence by name and `collect_sites` resolves the matched seeds; the
`name_match_queries`, `name_lookup_keys_checked`,
`package_evidence_index_entries` and `package_evidence_match_entries`
counters bound that work, and `package_search_seeds` (one per declaration
per level, ordinary and test searches together) proves a helper several
changes reach is searched once (`package/references/search/tests.rs` proves that
absent seeds add none). With the cache disabled every
related file is analyzed, and the report must stay byte-identical. `cli/src/blast_radius.rs` only
writes the report (listing, `--json` envelope with
`BLAST_REPORT_SCHEMA_VERSION` (2), `--jsonl`, `--count`) and returns the exit
status (1 when `report.errors` is nonempty). One `change_meta` encoder
serves `--json` and `--jsonl` (`TestMeta`, `PlacementMeta`, `NextestMeta`,
`TestDiscoveryMeta`; every nested path through `portable_relative`), and
`CoverageMeta::test_search` rides on every JSON Lines line. The listing's
`write_tests` prints a `Tests (depth N[, name-only paths followed])` block
only for a searched change (`(no tests found)` when empty, then one
`Limits:` line of nonzero counters); skipped and formatting-only changes
print none, and `write_terminal` prints test-search coverage not already in
the ordinary coverage under `Test search (also limited by)`.

Tests: `cli/tests/changed/blast_radius.rs` (exact listing, JSON, exit
codes, worker/cache equivalence), `lib/tests/l1/blast_radius.rs` (scope,
tiers, exclusions, threshold, freshness), `lib/tests/l1/blast_radius_tests.rs`
and `blast_radius_test_placements.rs` (test selection, witnesses, limits,
placements and selectors through the public API), and the L2
`check_blast_radius` in `cli/tests/level2_declarations.rs`. User contract:
[Blast Radius](../../../tree-hugger/docs/blast-radius.md).

## Package identity for reports

For package reporting, sniff exposes `detect_repo_structure_or_root_package`,
`PackageNameSource`, and `PackageOwnershipLookup`. Capture one structure catalog
and borrowing lookup; check the deepest owner's `name_source == Manifest`
before treating its display name as declared identity. Root `relative` is empty
(render it as `.`). Use `GitRepo::discover(...).repo_root()` for the active
worktree root, with the scan root outside Git.

`cli/src/grouping.rs::Catalog::capture` runs only for `ReportFormat::Stats`,
before prelude/source analysis and any output. Errors exit 1 with catalog/root
context and repair guidance; absence succeeds. `declarations::tally` creates a
group from each selected native analysis path before settling its result, then
adds selected records to both overall and group counters (classes: containers).
Synthetic export ownership uses the prelude analysis path, never the target
`source.file_path`. `Grouping::finish` sorts by portable relative path then
name,
Unassigned last; groups use native directory keys and stay outside cache
entries.
`stats::write_json` emits `package_root_dir` before overall `stats`, then
`groups` before final `errors` at report version 1. One `as_json` projection
keeps overall/group shapes identical; a null package is Unassigned. Terminal
`write_grouped_terminal` prints All selected declarations then sorted
`name (path)` sections and Unassigned, reusing the existing tables. Headings
use `render::literal` with Prose and no wrapping; plain strips escapes.
The discovery path frame is independent of scan `root_dir`, and empty reports
still include it. Output goldens intentionally include the new sections and
fields; their JSON normalizer redacts both absolute roots. Targeted L1 coverage:
`just test grouping
--test-threads 4`, including bin unit tests and `symbols::grouping_core`.
`symbols::grouping_acceptance` exercises normal CLI membership (Cargo/npm),
shipped lib/CLI manifests, linked-worktree roots, external explicit files,
filters, partial failures, cross-package prelude exports, and warm manifest
renames with unchanged cache bytes and zero parse work. Its shared assertion
checks all grouped counters and ratios against overall stats. Alias cases use
forced-language positional explicit files; outside-root cases use `--file`.
Native Windows spelling coverage is cfg(windows); filesystem non-UTF-8
coverage is cfg(target_os = "linux") because APFS rejects those filenames.
These remain L1 in the declared symbols target, not terminal tests.

User-facing package stats guidance lives in the
[`hug` CLI guide](../../../tree-hugger/docs/cli.md#package-stats) and
[Symbol Reports](../../../tree-hugger/docs/symbol-reports/package-stats.md).
The topic's flow distinguishes file-level group initialization (including
failed/zero-match files) from declaration-level counting. The
[release
notes](../../../tree-hugger/docs/release-notes.md#automatic-package-sections-in-stats)
show the intentional before/after terminal change; additive envelope fields
retain report version 1 independently of symbol-record schema versions.
