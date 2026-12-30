# Test Fixtures, Source Guards, and the Entry-Point Parity Matrix

Detail behind the "Testing and verification" section of [SKILL.md](SKILL.md).

A fixture that needs a repository runs `git init`: a bare `.git` directory is
not a repository to a prepared request context, so `&`/`^`, the `::file-links`
repository icon, and the relative boundary would all see none.

Deterministic `md` integration tests must launch through
`cli/tests/common/fixture.rs`'s `CliProcessFixture`. Its builder pins
fixture-owned CWD/home/config/cache/temp, scrubs Git/application/rendering
inputs, and supplies a portable minimal PATH. Use its named `host_path`,
`fake_only_path`, `ambient_context`, or `inherit_no_env` policy before
`build()` when the tested behavior requires an escape.

A test whose subject *is* a pinned rendering or darkmatter application input
declares that claim on the builder too — `rendering_input`,
`rendering_input_removed`, `application_input`, `application_input_removed`,
or `plain_terminal(columns, lines)` for the whole fixed-size no-color frame.
The home/config/cache/temp anchors and the Git plumbing are containment and
have no declared override at all: handing one back re-contaminates the child.
`cli/tests/common/protected_env.rs` is the shared classification both the
builder and the guard read.

`SHELL` is one of those application inputs and is removed by default: `md`
asks the login shell about every command name `PATH` does not carry (alias
lookup) before it decides the command's approval, and an inherited shell that
does not answer holds the run for the two-second lookup bound (2.1 s per such
test on the Windows rig). A test of the login shell declares a stub with
`application_input("SHELL", …)`.

Do not hand-build an `md` command or undo isolation afterward;
`cli/tests/l1/spawn_site_guard.rs` rejects raw spawns, post-build CWD/PATH/
environment-clear escapes, a post-build `.env`/`.env_remove` naming any
protected key, and stale exemptions.

Tests that build an HTTP client (`remote_fetch` `persistent_cache_tests` /
`integration_tests`, `provider_network`, preflight remote, `effects`) hit
nextest's 30 s timeout when host load far exceeds core count, and do so as a
cluster. Check `uptime` and re-run exactly those tests at `--test-threads 2`
before treating a timeout as a regression; never run `just lint` concurrently
with `just test`.

YAML document corpus: `lib/tests/l1/shipped_schema_corpus.rs::every_kinded_schema_artifact_passes_its_definition_through_the_registry`
validates every `schema`/`schema-trigger`/`yaml-schema` file in its listed
folders through `validate_yaml_document`, one registry per folder. A file the
corpus `EXCEPTIONS` table classes `Draft`, `EnvelopeRejected`, or
`Placeholder` is skipped; when a fix makes such a file valid, delete its
exception (the classifying test fails until you do) and the corpus then
checks it. Design drafts inside a feature/fix directory and frozen golden
inputs are snapshots: never edit them to make a corpus pass. Whole-YAML test
fixtures carry no `---` fences (they would be a second document). The
loader, selection, registry, and kind-check matrices are in-process lib
suites (`yaml_document_loading`, `yaml_document_selection`,
`yaml_kind_registry`, `kind_semantic_checks`); CLI and DMLS suites only wire
a control plus one or two invalid shapes.

The ordinary local L1 recipe excludes `slow_` tests and leaves the internal
`terminal-tests` / `browser-tests` build features disabled. Tier recipes enable
their required targets; CI enables both features when constructing all-tier
coverage.

**Located-diagnostic guard.** `located_diagnostic_guard.rs` in darkmatter
lib, cli, dmls and claudine lib, cli runs the shared engine
`cli/tests/common/located_diagnostic_guard.rs` over that crate's `src/`. Every
construction of a position with a line needs an entry keyed
`(path, item, count)`: `Captures` (the item must hold a capture spelling from
`CAPTURE_SPELLINGS`), `CapturedBy` (the named item must), or `NoSite` with a
reason. `LinkOnly` names an accepted file-only producer by item and a code
`anchor`. Counts are per construction, not per route: an item whose one
construction is reached by a capturing and a non-capturing caller says so in
`how`. Removing a `LinkOnly` entry does not fail the guard; a changed anchor
does. The engine's self-tests are in darkmatter-cli's guard file.

**Context guards.** `context_construction_guard.rs` in darkmatter lib, cli,
dmls, messenger lib/cli, claudine lib/cli, and claudine-gen runs the shared
engine `cli/tests/common/context_guard.rs` over that crate's `src/`:
construction (`FileResolutionContext::new|from_snapshot`, `::from_process`),
optional context (`Option<[&]FileResolutionContext>`, no allowlist allowed),
and ambient state (`std::env::*` reads, `dirs`/`home`/biscuit-file
`home_dir`, `capture_env`, `.resolve()`/`.resolve_from(..)`/`.resolve_target()`,
`PortablePath` without `with_ctx`). Allowlists are exact
`(gate, path, identifier, count, reason)`; a read may be listed only when it
feeds neither file resolution, `ctx.*`, nor `env.*`. A failing guard prints
the `Allowance` to paste; fix the read instead when it resolves a path or
seeds `ctx.*`. The production-scope rule (`#[cfg(test)]` blanking) lives in
`source_scan::production_sources`, shared with
`semantic_results_never_persist.rs`; files below an inline
`#[cfg(test)] mod tests { .. }` (its `tests/` directory) are test-only too.

**Template inventories.** A new `EvaluationLookup` implementation must be
classified in `lib/src/markdown/compose/tests/lookup_parity.rs::INVENTORY`.
The restricted `FactsLookup` is covered through public template admission and
rendering tests, since it has no ambient namespaces. Register a new shipped
partial in both `schemas/embedded.rs::SHIPPED` and that module's expected-table
test, then regenerate shipped artifacts. Classify a new trigger in
`lib/tests/l1/shipped_schema_corpus.rs::EXCEPTIONS` as `Class::Trigger`, so the
corpus checks its inline payload instead of trying to load it as a schema.
User-event assets additionally need
`just user-event-catalog --write`; the Cargo build checker rejects a stale
literal inventory before semantic L1 verification can run. Write mode generates
the classification partial before a rebuilt check loads it, so a stale active
code cannot prevent its own regeneration.

**Glob guard.** `lib/tests/l1/glob_implementation_guard.rs` keeps
`GlobReference` the one glob implementation. It scans the production source
of biscuit-file, darkmatter, darkmatter-cli, dmls, claudine, and claudine-cli
for glob-library identifiers (`globset`, `GlobBuilder`, `GlobSet[Builder]`,
`GlobMatcher`, `Glob::`, `ignore`'s `OverrideBuilder`/`GitignoreBuilder`/
`TypesBuilder`, other glob crates) against an exact per-file allowlist (the
`GlobReference` module's `parse.rs`/`roots.rs`, `toc_linking/filter.rs`, DMLS
`workspace/discover.rs` and `overlay/schema.rs`), and pins each package's
non-dev glob-crate dependencies (that is what catches the `glob` crate, whose
name biscuit-file's `file_reference::glob` module shares). `ignore`'s
`WalkBuilder` is a walker, not a matcher, and is allowed. Match file
references with `GlobReference`; extend the allowlist only for globs that are
not file references (heading text, editor configuration), and add another
package's allowlisted file to `lib/Cargo.toml` `source-inputs`. It reads its
39 MB of source through `source_scan::production_sources_where`, which blanks
only the files whose raw text names an identifier (and the files that could
declare one of them test-only); blanking every file took 1.4 s alone on Linux
in debug. A new gate that searches for a few identifiers does the same.

**Schema-variable docs guard.**
`lib/tests/l1/schema_roots.rs::no_doc_or_skill_names_the_singular_schema_variable`
walks `darkmatter/docs`, `claudine/docs`, `biscuit-file/docs`, and the
darkmatter, claudine, and biscuit-file skills, and fails on the whole-word
singular spelling of the variable (plural `SCHEMAS` with its `S` dropped):
the variable is `SCHEMAS_DIR` and names the schemas folder itself. Describe
the singular form in prose; spelling it in a scanned file turns the guard red.

**Entry-point parity matrix.** `lib/tests/common/entry_point_parity/mod.rs`
holds the fixture (monorepo + fixture `HOME` + `outside.md`), the
`EntryPoint` enum with exhaustive `owner()`/`rows()`, both tables, and
`ParityReport`. Runners: `lib/tests/l1/entry_point_parity.rs` (pipeline,
pre-flight, schema validation), `cli/tests/l1/entry_point_parity.rs` (`md`),
`dmls/tests/l1/entry_point_parity.rs`, and
`claudine/cli/tests/l1/entry_point_parity.rs` (`claudine compose --dry-run`
for documents; for Table 2 values, `claudine __complete … compose <value>
resolved=` (completion resolves only the committed prompt, so the value is
that prompt and every target of that runner's second fixture declares
`resolved: enum(t<N>)`; no suggestions is `Observed::Unresolved`), the same
value composed as the prompt argument, and a `target=<value>` schema value).
The same module's `CrossRepositoryFixture` (`launch/` and `source/` Git
repositories with disjoint `magic.md` markers and `order.yaml` enums) backs
the library, `md`, and Claudine runners' `external_*` tests (DMLS's request
belongs to the document's repository by design): a source in another repository takes `&`,
`^`, and bare root lookups from its own repository and `@` from the launch
scope. `reference_bare_schema_roots.rs` (library) and `reference_bare_schema.rs`
(CLI) also hold the nested-checkout fixtures (`NestedCheckouts`,
`nested_checkouts`): a component inside the launch checkout made with a
`.git` file naming a separate Git directory, and one nested in an unrelated
checkout beside a `seed.md` included before and after it, so a containment
shortcut or an order-dependent repository memo fails them. A CLI that rebuilds a context at a foreign document's directory must
copy the launch scope back (`derive_in_own_repository`, as
`MdRequest::document_context` and the library's source admission do); Claudine completion uses
`claudine::composition::derive_request_context_for_source`, composition's
policy.
The library and DMLS runners take every form at every depth. The `md` and
Claudine runners are processes, so they take only `PROCESS_FORMS` (beside,
`^`, configured `@`, `~`, tree escape: one per context input) at the deepest
depth plus the absolute-opened document, and one glob row; a spawn per cell
made the full cross product cost minutes of CPU while re-testing shared
resolution code. Add a process row only for a new context input.
`EntryPoint::MdArgument(MdRoute)` is one entry point per `md` route that
reads a file argument (render, compose, clean, toc, get, set, rm, hash, both
delta slots, graph, edit, validate refs, schema validate/detect/triggers,
code-block `--file` and default); each route is observed through its own
result (heading, title, hash, reported path, `Document:` line). `compose`
runs the process forms from both launch directories plus an absolute path,
the four malformed introducers with matching literal files
(`ParityFixture::write_route_files`), and `./@`; every other route runs one
cell (`^area-doc.md` from the package), enough to fail a route that bypasses
the shared reader. The mutating routes (`rm`, `edit`) run serially on a
restored fixture.
Glob rows (`Row::GlobDocument`/`GlobValue`, `GlobForm` × `GlobConsumer`)
cover `::file-links`, `find_files()`, and `match()` validation (Table 1) and
`match()` completion and caller-value validation (Table 2) against written-out
native orders (`PACKAGE_ORDER`, `REPOSITORY_ORDER`); a `::file-links` tree and
per-value validation compare as sets (`Observed::FileSet`), and completion's
expectation drops `_`-prefixed folders (one-way parity). A `match()` cell is
a root union whose other arm is `enum(glob-rejected)`, never a missing
required property, which DMLS does not report outside strict mode. The ENTER
chooser walk (`file_candidate_paths`) needs a terminal, so its runner is the
claudine binary's unit test `completion/schema_completion/parity_tests.rs`
(`EntryPoint::ClaudineChooser`, `Owner::ClaudineCliChooser`).
Each variant must invoke the feature it names: never stand one entry point in
for another. A new entry
point is an `EntryPoint` variant plus rows; a failing cell is an entry-point
defect, never a table edit. A caller-supplied `../` that leaves the
repository is `InvalidReference` at every entry point, `md`'s arguments
included (no `allow_external_relative`). No runner skips cells by OS:
`RequestSnapshot::from_process` reads the home env-first (`USERPROFILE` on
Windows), so a `CliProcessFixture` home reaches `md` and `claudine`.
`@configured-doc.md` lives only under `home/.claudine/prompts` (Claudine's
user prompt root; the `md` runner passes it as `md --magic-root <DIR>`, and the
library and DMLS runners register it on their snapshot; production DMLS has no
extra-root setting). Every runner runs every form. DMLS runs every consumer at
every editor surface (graph through the test `Oracle`; code actions assert no
create-file fix except for a broken Markdown link). Compare failures only by `ResolutionFailure`:
`MarkdownError::resolution_failure()` walks the cause chain (nested children,
`TocLinkingError::Unresolved`, schema `file` values), a tolerated failure's
`ComposeWarning::resolution_failure` carries it, and `md` renders it as a
`failure: <kebab-class>` row on every block and warning except the reference
report, whose reason phrase states it
(`darkmatter/docs/errors/file-reference-failures.md` is its user contract);
Claudine's prompt-argument errors carry the same row
(`CompositionError::resolution_failure`).

## Reference report in a real terminal

`cli/tests/level2/level2_reference_report.rs` proves what a pane shows on each
route that prints the report: `md validate refs`, `md graph --validate`, and a
`md compose` refusal on stderr with stdout redirected. Style is read per cell by
replaying the capture's SGR. tmux gets the owned, resized panes; its capture
carries no hyperlinks, so the location's OSC 8 link is checked on WezTerm, which
orders link parameters itself. Without a WezTerm socket those tests skip and
pass; `XDG_RUNTIME_DIR=<empty dir> wezterm-mux-server` opens no window, and
`WEZTERM_UNIX_SOCKET=<dir>/wezterm/sock` makes them run. Byte contracts (plain, data, exit codes) stay in
Level 1 (`lib/tests/l1/reference_report.rs`, `cli/tests/l1/reference_report.rs`).

A real-terminal test that measures a column or a wrap width sets `style.mx=0`:
`md render` gives a styled terminal two-column side margins, so every measured
column is otherwise two too large. `level2_layout_dimensions.rs` covers the
margins themselves.

## DMLS sessions

`dmls/tests/common/mod.rs`'s `LspFixture` runs the server in process. Wait on
what the assertion needs; a response proves only that its request ran:

| To assert | Wait with |
| --- | --- |
| an edit's diagnostics, or that nothing was published | `barrier()`: handled, published, worker jobs submitted |
| anything a schema registry decides, hover of a host's types | `wait_for_registry_jobs()`: a barrier, plus those jobs and the host presentations |
| the above, when `workspace/symbol`'s index build does not matter | `flush_server()`; never in a test that counts parses |
| a worker event | `wait_for_event(..)` **before** any barrier, which discards earlier events |
| several messages seen at once | `start_with_inbox_gate`, then `hold_inbox()`, send, `wait_for_admitted(method)` per message, `release_inbox_hold()` |

`take_buffered_diagnostics(uri)` returns the newest buffered publication first
and `discard_diagnostics()` drops them all. To count work, settle, snapshot
`dmls::work_counters::work_counts()`, act, then wait without sending a
document request, which could itself analyze
(`tests/l1/work_amount.rs`). Write each document to disk before opening it:
a buffer with no file refreshes every open document. Details: "L1 sessions"
in [dmls.md](dmls.md).

## DMLS full-graph oracle

`dmls/tests/common/oracle.rs` builds one `WorkspaceGraph` over every Markdown
file of a corpus and answers references, heading rename, `willRenameFiles`, and
workspace symbols through the same provider functions the router calls, as
sorted `OracleLocation`/`OracleEdit`/`OracleSymbol` values. It is the reference
any narrowed (per-request, small-graph) answer must equal. It owns its own
sequential parse loop and is the only graph over every listed file (production
has none). Its corpus
is `dmls/tests/fixtures/index_store_corpus/`, materialized into a tempdir by
`Corpus::materialize` (which adds the `.git` markers, a fixture home, the
absolute-link file, and the symlinked directory at runtime). The self-check in
`tests/l1/index_store_oracle.rs` pins hand-computed answers, including current
behavior that may look surprising (no percent-decoding, case-sensitive wiki
names, ambiguous wiki links counting for every candidate); keep it passing
when changing the oracle.

## Collection (`::map` / `::filter`) tests

- `darkmatter/lib/tests/l1/collection_blocks/` (`grammar`, `types_values`,
  `scope_schedule`, `pipeline`, `budget`, `docs_corpus`, `support`) plus
  `collection_{analysis,execution,effects,discovery}.rs`. Fixtures live in
  `tests/fixtures/collection_blocks/`.
- `docs_corpus.rs` parses the fenced `md` examples of `map.md`, `filter.md` and
  `iterables.md`: a block counts when its opener is at column 0 and contains
  neither `<` nor `...`; prose containing "mismatched", "invalid" or
  "malformed" marks an expected `directive/invalid-option`, `directive/malformed`, `directive/unclosed`, `directive/unopened` rejection. Keep those
  conventions when editing the pages.
- Count effects with controlled handlers to prove short-circuiting; use small
  limits for budget boundaries and keep one defaults-parity assertion.
- CLI: `darkmatter/cli/tests/l1/{collection_blocks,compose_collection_controls}.rs`;
  DMLS: `dmls/tests/l1/collection_editor.rs`; Claudine compatibility:
  `claudine/lib/tests/l1/collection_host_compat.rs`.
- Expression-call acceptance: `lib/tests/l1/collection_expression_surfaces.rs`
  covers typed frontmatter, body and block conditions, nested scope, warnings,
  and inserted-text provenance; CLI wiring is in `compose_call_warnings.rs`.
  Claudine's `collection_host_compat` tests prepare dependency gates against
  fixture-owned specs and execute the initialize event with its host binding
  view, without providers or shells.

## Shell permission tests

A shell test never reads or writes the process home's `~/.darkmatter.yaml`.
Pin the configuration: lib unit tests use
`shell_expansion::test_shell_config(home, &rules)`, `lib/tests` use
`request_support::shell_config(home, &rules)` (and `saved_shell_rules(home)` to
read what an "always allow" saved), both returning a user-only
`ConfigSnapshot` for `ComposeOptions::with_config_snapshot`; `md` process tests
call `CliProcessFixture::shell_permissions(&entries)`. Repository layers need a
real committed tree: `git init` + commit (`lib/tests/l1/shell_permissions.rs`)
and `ComposeRequest::prepare` from the repository root. No
`.darkmatter-shell-whitelist`/`-blacklist` file is read anywhere but the
temporary migration (`config/migration.rs`).

**Permission parity.** `lib/tests/fixtures/permission_parity/cases.json` is
one table of commands, file reads, URL reads, and exclusions with the
decision every consumer must reach (`preapproved`, `approval-required`,
`refused`). `lib/tests/l1/permission_parity.rs` (md pre-flight and slot
gate), `claudine/lib/tests/l1/shell_permission_parity.rs` (`shared_fixture`:
Claudine preparation beside md), and
`dmls/tests/l1/shell_permission_classification.rs` (passive verdicts of the
literal command rows) each `include_str!` it; add a row there, not a copy in
one suite.

## Proving a passive path has no effects

Completion, and anything else that must not evaluate, needs a positive assertion and a
control as well as the absence: a document that fails to parse also runs nothing, so "no
sentinel" alone passes for the wrong reason. `cli/tests/l1/path_completion.rs` is the example.

- Use the `darkmatter-argv-recorder` program as the sentinel, approved in the fixture
  home's `permissions.shell-commands` (`CliProcessFixture::shell_permissions`). It exists on every platform, and `read_argv_records` shows exactly what ran.
- Compare the whole fixture workspace before and after, which also catches a cache write.
- Run the control afterward: composing the same document runs the recorder, and the mock
  server answers an allowed composition.

## Launching the user's editor

Point `EDITOR` (and clear `VISUAL`) at the `darkmatter-fake-editor` binary
(`test-fixtures`; Claudine's twin is `claudine-fake-editor`), never a real editor or
a shell script. Its body is `test_toolkit::fake_editor`: environment variables make it
record argv (`FAKE_EDITOR_RECORD`), write or atomically replace the target (the last
argument), delete it, exit nonzero, report which streams were terminals, spawn a
sleeping child (`FAKE_EDITOR_PIDS`), ignore `SIGTERM`, pause until the test removes a
marker and then exit normally (`FAKE_EDITOR_PAUSE`, for changing the target while the
editor is open), or hold until killed after creating a ready marker (`FAKE_EDITOR_HOLD`). Wait on the marker, never on a sleep.
Cargo builds the binary only for its own package's tests, so editor-launching tests
live in `darkmatter/cli/tests/l1/`; the L2 tier needs `test-fixtures` too, which
`just test-l2` and CI both enable for the CLI.
For `md compose` runs, set the editor environment on the spawned command (not the test
process), give the command a wide `COLUMNS` so a failure line naming two temp paths is not
shortened by the terminal, and set `DISPLAY` so Linux admits the fake editor installed as
`code` (`cli/tests/l1/compose_edit_action.rs`). A terminal-editor handoff needs a real
terminal: `cli/tests/level2/level2_edit_action.rs` runs `sh -i` in a detached tmux pane,
waits for the editor's record file before typing, and sends `SIGINT` to `md`'s own PID
(a typed Ctrl-C reaches the editor, which owns the foreground). Compare `stty -a`
without `pendin`, a bit the kernel flips while input is pending.
- To count work, `work_counters` is on `darkmatter-cli`'s dev-dependency, so a CLI unit test
  can read it, and `simplified_schema::resolve::observed::collect` lists the schema files
  read. The baseline schema costs hundreds of expression parses on a first use, so compare
  warmed runs instead of asserting zero.
- Real Tabs live in `cli/tests/level2/level2_path_completion.rs`: `spawn_program` through
  `env -i` with a fixed `PATH`, so no developer configuration reaches the shell. Assert the
  whole finished line, since `capture-pane` trims a trailing space, then run it.

## `load_data` tests

- Library: `lib/tests/l1/load_data_execution.rs` (results, typed
  `DataError`, read set), `load_data_diagnostics.rs` (projected records:
  code, call-site `source`, `data_location`, expected/actual types, reference
  fields), `load_data_passive.rs` (passive verdicts and static typing; no
  filesystem context, so nothing can be read), and `load_data_runtime.rs`
  (one runtime across passes, the memo-emptying rule, remote policy, every
  surface's read set). The options suites: `load_data_options_passive.rs`
  (passive option verdicts and their ranges), `load_data_options.rs`
  (execution matrix, aliases, memo counts per layer), `load_data_headerless.rs`
  (`header: false` rows and positions), `load_data_options_remote.rs`
  (extensionless URL with `format`, host policy over a warmed memo),
  `load_data_options_slots.rs` (observations, slot gate, generation over all
  three layers), and DMLS `dmls/tests/l1/option_arguments.rs` (option key and
  value completion, ranged diagnostics). The catalog's option examples are
  pinned by `catalog/tests.rs::load_data_function_page_shows_option_examples`.
  CLI: `cli/tests/l1/load_data.rs` (one route per
  loader family and the envelopes); read-set and mismatch conformance lives
  in `output_envelope.rs`, not repeated there.
- Every fixture is a temporary directory and every request is anchored
  there. A command that rewrites a data file uses `git config --file`
  (in-place, valid TOML, `git` on every host), not a shell-specific write.
- Prove memo reuse with a caller-attached runtime
  (`ComposeOptions::with_data_runtime`) and `DataRuntime::stats()`
  (`reads`, `parses`, `binds`, `source_hits`, `bind_hits`,
  `contract_preparations`), never with timing.
- CSV/TSV readers live in biscuit-file's feature-gated `l1-delimited` target;
  its `just test` enables `delimited`, so a bare `cargo nextest -p
  biscuit-file` without the feature skips them.

## Documented `md` examples

`cli/tests/l1/docs_style_examples.rs` parses every `md` command in the sh
fences of the render-surface docs (`docs/cli/*`, `cli/README.md`,
`layouts-and-style.md`, `docs/rendering/{style,mermaid,code-highlighting}.md`)
through `Cli`, `validate_subcommand_usage`, and render/setter preparation,
prepares each YAML fence with a root `style:` with no warning allowed, and
pins `docs/cli/index.md`'s `md --help` sample to the generated help. An
example that shows a usage failure carries `# exit 2` or `# usage error` and
must fail; a runtime failure goes in a `text` fence. A new doc that shows
render commands gets its own `#[test]` with `include_str!` inside it.
