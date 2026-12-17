---
spec: claudine/features/2026-12-04-blast-radius/spec.md
plan: claudine/features/2026-12-04-blast-radius/plan.md
implemented-by: claude/opus
started-phase: 1
decisions-for-review:
    - |-
      Phase 1 exposes `blast_radius_with(provider, request)` and the `BlastRadiusProvider` trait, but not yet the plan's `blast_radius(&BlastRadiusRequest)` or the default in-process provider. Rule 8 names `blast_radius()` as the public function; there is nothing to compute a real report with until Phase 2's repository facts and Phase 3's assembly land. The alternative was a placeholder in-process provider that always fails, which would need its own registered error code just to say "not built yet". Phase 3 adds `blast_radius()` as `blast_radius_with(&InProcessProvider, request)`; nothing here needs redoing if the reviewer prefers a different name for the provider-taking entry point, beyond renaming it.
    - |-
      `BlastRadiusRequest` carries `checkout` (the admitted checkout root), `relative_roots_from` (the launch directory for the CLI, the composing document's directory for an expression) and `options`. Rule 8 says the boundary also supplies the caller's read policy; no read-policy type is threaded yet because nothing reads through it until Phase 3 (documents) and Phase 4 (expression binding). Those phases add the field. If a reviewer wants the read policy in the request now, it is an added field and a constructor change in the tests.
    - |-
      The version 1 report's nested shape was chosen here; the spec fixes only the top-level fields. Notable choices: `bracket` serializes as the number 1/2/3; a selector is tagged by `runner` (`nextest`, or `unplaced` with a reason and any known nextest facts); a change row has an `analysis` field (`compared`, `not_source`, `grammar_unavailable`, `unreadable`, `parse_failed`) so a file with no analyzed declarations still says why; a candidate reached only by a file read has `distance: null` and `proof: file_read`, which sorts after every numbered distance; packages are identified by manifest path with name and area beside it, and `launch_directory` sits on the bracket entry, separate from the area. Every field is always written (`null` or `[]`, never omitted). The alternatives (omitting empty fields, string bracket names, separate arrays per bracket) were rejected because the spec asks for absence to be distinguishable and for stable ordering across callers. Changing any of these means editing `darkmatter/lib/src/blast_radius/report.rs`, its golden test, and `darkmatter/docs/topics/blast-radius-report.md`; later phases produce into this shape.
    - |-
      The report derives `Serialize` only, not `Deserialize`, because its `diagnostics` reuse Darkmatter's shared `Diagnostic` record, which serializes as the finished user event and has no deserializer. Parity checks (Phase 5) compare parsed JSON values. The alternative was a report-local diagnostic type, which would drift from the record Claudine already consumes (rule 10 asks for the shared record).
    - |-
      Fatal errors carry typed snake_case reasons: `InvalidBaseReason` maps Sniff's eight typed base failures (`unresolved_reference`, `non_commit_reference`, `no_upstream`, `detached_head`, `unborn_head`, `missing_base_ref`, `base_ref_not_symbolic`, `no_merge_base`); `GitObservationReason` and `DocumentRootReason` are small closed sets. The Rust `Display` text is a fallback only; registering the `blast-radius/*` events with templates that word the message is left to Phase 3, where the producers exist. If a reviewer wants the event registration in Phase 1, it moves the template, catalog and producer-contract work earlier but changes no type here.
    - |-
      At the grammar boundary, `tree_sitter_language()` and `grammar_for_path()` now return `Result<_, GrammarUnavailable>`, and `SourceFile::parse` fails with a new `TreeHuggerError::GrammarUnavailable { path, source }` (`hug` error kind `grammar_unavailable`) rather than reusing `UnsupportedLanguage`, so a caller can tell "recognized but not compiled in" from "not a language". `detect()` and `tree_sitter_language_for_extension()` keep their `Option` signatures and return `None` for an omitted grammar, as for an unknown extension; their callers only ever ask "can I parse this?". Per-language reference fact parsers find no facts without their grammar, and a `Package.swift` in a build without Swift gets its own limit reason. Reversing the `Option` choice means changing those two signatures and their few callers.
source_files_during_phase_1:
    - Cargo.lock
    - tree-hugger/lib/Cargo.toml
    - tree-hugger/cli/Cargo.toml
    - darkmatter/lib/Cargo.toml
    - tree-hugger/lib/src/shared/symbol.rs
    - tree-hugger/lib/src/error.rs
    - tree-hugger/lib/src/file/source_file.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/ignore_directives.rs
    - tree-hugger/lib/src/queries/mod.rs
    - tree-hugger/lib/src/file/extract/attributes.rs
    - tree-hugger/lib/src/file/extract/classify.rs
    - tree-hugger/lib/src/file/extract/complexity/tests.rs
    - tree-hugger/lib/src/package/references/c/facts.rs
    - tree-hugger/lib/src/package/references/csharp/facts.rs
    - tree-hugger/lib/src/package/references/go/facts.rs
    - tree-hugger/lib/src/package/references/java/facts.rs
    - tree-hugger/lib/src/package/references/lua/facts.rs
    - tree-hugger/lib/src/package/references/perl/facts.rs
    - tree-hugger/lib/src/package/references/php/facts.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/scala/facts.rs
    - tree-hugger/lib/src/package/references/shell/facts.rs
    - tree-hugger/lib/src/package/references/swift.rs
    - tree-hugger/lib/src/package/references/swift/facts.rs
    - tree-hugger/cli/src/report.rs
    - tree-hugger/lib/tests/l1/grammar_tiers.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/phase6_neovim_query_reuse.rs
    - tree-hugger/lib/tests/l1/query_compile.rs
    - tree-hugger/lib/tests/l1/rule_registry_consistency.rs
    - tree-hugger/lib/tests/l1/symbols_occurrences.rs
    - darkmatter/lib/src/lib.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/report.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/blast_radius_report.rs
docs_updated_during_phase_1:
    - tree-hugger/README.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-reports/streaming-and-failures.md
    - darkmatter/README.md
    - darkmatter/docs/dependencies.md
    - docs/dependencies.md
docs_created_during_phase_1:
    - tree-hugger/docs/grammar-tiers.md
    - darkmatter/docs/topics/blast-radius-report.md
skills_files_updated_during_phase_1:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
packages:
    - tree-hugger
    - tree-hugger-cli
    - darkmatter
message-to-agent: |-
    Phase 1 is done: tree-hugger grammars are `lang-<name>` features (`core`, `extended` = default), Darkmatter depends on tree-hugger with `core` only, and `darkmatter::blast_radius` holds the version 1 report types, `BlastRadiusOptions`/`BlastRadiusRequest`/`BlastRadiusError`, the `BlastRadiusProvider` trait and `blast_radius_with(provider, request)` (normalizes the report). There is deliberately no `blast_radius()` free function or in-process provider yet; Phase 3 adds them on top of `blast_radius_with`. Produce into the existing row types in `darkmatter/lib/src/blast_radius/report.rs` (extend them there and update the golden test `darkmatter/lib/tests/l1/blast_radius_report.rs::version_1_serializes_every_row_kind` and `darkmatter/docs/topics/blast-radius-report.md`). That test module's `RecordingProvider` is the provider double for proving a passive path makes no provider call.
    Grammar API: `ProgrammingLanguage::tree_sitter_language()` and `grammar_for_path()` now return `Result<_, GrammarUnavailable>`; `SourceFile::parse` fails with `TreeHuggerError::GrammarUnavailable`. Never name a `tree_sitter_*` crate in non-test tree-hugger code; go through those accessors so the no-grammar and Core builds keep compiling (check with `cargo check -p tree-hugger --lib --no-default-features [--features core]`). Darkmatter's own test build resolves tree-hugger with Core only, so code reached from Darkmatter tests sees Extended languages as unavailable.
    The working tree also holds uncommitted `2026-12-06-symbol-index` files (its docs, spec, log, reviews and `tree-hugger/lib/tests/l1/symbol_index_design.rs`) that are not this feature's work.
    37 DMLS L1 tests are slow (5-8 s) before and after this phase; the cost is DMLS's startup registry preparation of Claudine's bundle (see the Phase 1 log), owned by the active DMLS performance fixes.
---

# Implementation Log for 2026-12-04-blast-radius (6 phases)

## Phase 1

### Starting state

- The working tree already held uncommitted changes from another feature
  (`2026-12-06-symbol-index`: `tree-hugger/docs/cache-design/symbol-index.md`,
  its spec, log, reviews and summary, and the new test module
  `tree-hugger/lib/tests/l1/symbol_index_design.rs` declared in
  `tree-hugger/lib/tests/l1/main.rs`). This phase did not touch them, and they
  are not listed among this phase's files.

### Declare analysis dependency

- `tree-hugger/lib/Cargo.toml`: the sixteen grammar crates are optional, each
  behind `lang-<name>` (`lang-javascript`, `lang-typescript`, `lang-cpp`,
  `lang-csharp` spelled as rule 2 requires). `core` lists Rust, Python, Bash,
  JavaScript, TypeScript, Lua, Go; `extended` is `core` plus Zsh, PHP, C,
  C++, C#, Java, Scala, Swift, Perl. `default = ["extended"]`.
- `tree-hugger/cli/Cargo.toml`: `default-features = false, features = ["extended"]`.
- `darkmatter/lib/Cargo.toml`: new edge `tree-hugger` with
  `default-features = false, features = ["core"]`. Cargo.lock gains only the
  `darkmatter -> tree-hugger` dependency line; no new package.
- SQLite alignment (`cargo tree --locked -p <pkg> -e normal`): `tree-hugger-cli`,
  `darkmatter-cli`, `darkmatter-lsp` (DMLS) and `claudine-cli` each resolve one
  `libsqlite3-sys v0.28.0` under `rusqlite v0.31.0`. Release-package closures:
  `tree-hugger-cli` carries all sixteen grammar crates; `darkmatter-cli`,
  `darkmatter-lsp` and `claudine-cli` carry exactly the seven Core grammars.

### Tier grammar builds

- Grammar boundary in `tree-hugger/lib/src/shared/symbol.rs`: new
  `GrammarUnavailable { language }` error and `ProgrammingLanguage::cargo_feature()`
  / `grammar_available()`. `tree_sitter_language()` and `grammar_for_path()`
  now return `Result<_, GrammarUnavailable>`; `detect()` and
  `tree_sitter_language_for_extension()` return `None` for an omitted grammar.
  `from_extension`/`from_path` recognition is unchanged and never gated.
- `TreeHuggerError::GrammarUnavailable { path, source }` is what
  `SourceFile::parse`, `FingerprintInputs::shipped` and the cache's
  fingerprint lookup return; `hug` reports it with error kind
  `grammar_unavailable` (`tree-hugger/cli/src/report.rs`).
- Direct grammar consumers under `package/references/` (`rust`, `go`,
  `python`, `java`, `csharp`, `php`, `scala`, `swift`, `lua`, `perl`, `c`,
  `shell` facts, and `swift.rs`'s manifest check) go through the fallible
  accessor and find no facts without the grammar. A `Package.swift` in a build
  without the Swift grammar gets its own limit reason ("is not read: this build
  omits the Swift grammar") instead of being reported as a syntax error.
  `IgnoreDirectives::parse_with_tree` falls back to line parsing. Test-only
  code (`queries/mod.rs`, `extract/{attributes,classify}.rs`, complexity
  tests, four L1 files) uses `.expect("grammar compiled in")`.
- C/C++ header guessing and the Bash/Zsh family need no special code: each
  extension maps to one language (`.h` is always C), and that language's own
  feature decides availability.
- Builds: `cargo check --lib` and `cargo clippy --lib` of `tree-hugger` with
  `--no-default-features`, with `--no-default-features --features core`, and
  with the default (Extended) all compile with no warnings.
- Shared cache across tiers, proven with a throwaway crate outside the repo
  (`/tmp/th-tier-*`, path dependency on `tree-hugger/lib`, one build with
  `tree-hugger/core`, one with `tree-hugger/extended`, one shared temp
  database, one Rust file):
    - Core first: key `8f894bfd…`, `Miss(Absent)`; then Extended: same key, `Hit`
    - fresh database, Extended first: `Miss(Absent)`; then Core: same key, `Hit`
    - the Core build reports `Java.grammar_available() == false` and a `.java`
      file fails with `GrammarUnavailable { path, source: GrammarUnavailable { language: Java } }`;
      the Extended build analyzes it
  This needs two builds of different feature sets, which no L1 test may
  compile, so it is recorded here rather than automated. The fingerprint
  inputs (version + extractor revision, the one grammar's identity, the
  language's query text, the rule metadata digest) never named the build's
  other grammars, so no fingerprint change was needed.

### Define report types

- `darkmatter/lib/src/blast_radius/report.rs`: the serializable version 1
  `BlastRadiusReport` (`version`, `base`, `changes`, `brackets`, `documents`,
  `coverage`, `diagnostics`) with every nested row type, and
  `BlastRadiusReport::normalize`, which puts every collection in report order
  (rule 7's candidate order: numbered distance, file-read-only candidates
  after, then proof `changed_test` > `established` > `resolved` > `name_only`
  > `file_read`, then selector and source).
- `darkmatter/lib/src/blast_radius/mod.rs`: `BlastRadiusOptions` (default
  base `ChangedBase::DefaultBranch`, depth `NonZeroUsize` 2,
  `document_roots: Option<Vec<String>>`), `BlastRadiusRequest`,
  `BlastRadiusError` (`blast-radius/no-checkout`, `invalid-base`,
  `git-observation-failed`, `invalid-document-root`, typed snake_case reasons),
  the `BlastRadiusProvider` trait and `blast_radius_with`, which returns a
  provider's report normalized. Exported as `darkmatter::blast_radius`.
- Docs: new `darkmatter/docs/topics/blast-radius-report.md` (the shape and
  ordering; `blast_radius()`, the in-process provider, and event registration
  marked **planned**), linked from `darkmatter/README.md` and the repo
  `darkmatter` skill.

### Requirement-to-test mapping

| Requirement | Boundary / tier | Test |
| --- | --- | --- |
| Tier features: one `lang-<name>` per grammar, `core`/`extended` membership, `default = ["extended"]`, every grammar crate optional | manifest read (F2, `include_str!` of the shipped `Cargo.toml`), L1 | `tree-hugger::l1 grammar_tiers::tier_features_list_the_ruled_languages`, `rule_spells_the_multiword_features` |
| Availability follows the build's features | crate API, L1 | `grammar_tiers::availability_follows_the_build_features` |
| Recognition never gated; `detect`/`tree_sitter_language_for_extension` agree with availability | crate API, L1 | `grammar_tiers::recognition_is_independent_of_the_grammar`, `tsx_keeps_its_own_grammar_identity` |
| A missing grammar is a typed parse error naming file, language and feature | filesystem + crate API, L1 | `grammar_tiers::parsing_reports_an_omitted_grammar`, `grammar_unavailable_names_the_language_and_feature`; in a real Core build: `darkmatter::l1 blast_radius_report::darkmatter_links_the_core_grammar_tier` (Darkmatter's test build resolves `tree-hugger` with exactly `core` + the seven `lang-*`, checked with `cargo tree -e features`, so the nine Extended languages take the unavailable branch there) |
| Core and Extended builds share cached Rust analyses | two separate builds + shared SQLite file (F3) | manual probe above (two feature sets cannot be built by an L1 test) |
| No-grammar, Core and Extended library builds compile | build | `cargo check`/`cargo clippy --lib` for all three, recorded above |
| Release closures carry their tier and one SQLite | build graph | `cargo tree --locked -p …`, recorded above |
| Version 1 serialization: every field, `null`/`[]` never omitted, both-sided move, deletion with base owner, unplaced selector, typed coverage | serde public result, L1 | `blast_radius_report::an_empty_report_writes_every_field`, `version_1_serializes_every_row_kind` (full JSON golden) |
| Deterministic ordering regardless of provider order | crate API, L1 | `blast_radius_report::order_does_not_depend_on_the_provider`, `candidates_order_by_distance_then_proof`, `normalizing_removes_exact_duplicates_only` |
| Option defaults; omitted roots vs explicit `[]` | crate API, L1 | `blast_radius_report::default_options_match_the_command_defaults` |
| Provider boundary: called once with the request, errors pass through with no report, codes in `blast-radius/` family, reasons as tokens | crate API, L1 | `blast_radius_report::the_provider_receives_the_request_once`, `a_provider_error_produces_no_report`, `fatal_errors_use_the_blast_radius_family`; `RecordingProvider` is the double later phases use to show a passive path makes no provider call |

The Input Robustness Matrix does not apply to this phase: no file format or
configuration loader was added or changed (the manifest test reads the shipped
`Cargo.toml` as data; Cargo itself loads it).

### Test scope

- **Bracket 1** (changed symbols): `hug blast-radius --base head --no-dependents`
  in `tree-hugger/lib` lists the changed grammar accessors, `SourceFile::parse`,
  `FingerprintInputs::shipped` and every per-language fact parser. Nearly every
  Tree Hugger test reaches one of those, so the bracket cannot be narrowed
  below 200 tests; went straight to bracket 2. (The `--exported --class signature`
  form reported "no changes" for this working tree, although
  `grammar_for_path`'s return type changed; the unfiltered report lists
  them.) The new test modules were run first as slices:
  `just test-slice 'test(/^grammar_tiers::/)'` in `tree-hugger/` (7 passed) and
  `just test-slice 'test(/^blast_radius_report::/)'` in `darkmatter/` (10 passed).
- **Bracket 2** (changed packages in full, `just test --no-fail-fast`):
    - `tree-hugger/`: 7410 tests, 7410 passed, none slow.
    - `darkmatter/` (darkmatter, darkmatter-cli, DMLS, the Zed CLI): 21773
      tests, 21773 passed, 10 skipped by the recipe, 37 slow (all DMLS; see
      below).
- **Bracket 3** (dependents): Tree Hugger's changed seam (the grammar
  accessors' signatures, the new error variant) has two dependents,
  `tree-hugger-cli` and `darkmatter`, both already run in full in bracket 2.
  Darkmatter's seam gained exports (`darkmatter::blast_radius`) and a
  dependency; no existing signature changed and no existing test of its
  public surface needed a new expected value. A search of every Darkmatter
  dependent's sources and tests (`claudine/*`, `biscuit-icon/cli`,
  `biscuit-speaks/cli`, `biscuit-terminal/cli`, `messenger`, `playa/cli`,
  `research`, `sniff/cli`) for `blast_radius`, `tree_hugger`, `tree-sitter` and
  `libsqlite3` finds no Rust test that uses the changed seam (only provider
  transcripts and a CI consolidation list), so no dependent test was selected.

### Slow tests

37 DMLS (`darkmatter-lsp::l1`) tests ran at 5.0–8.0 s on Linux in the
package run: `registered_error_codes::container_events::reads::*` (task_file,
inline_sequence, group_file, inline_group, catalog_document, catalog_file),
`claudine_task_guards::*` (13 tests), `claudine_schema_discovery::*` (7),
`claudine_editor_parity::*` (6), `lifecycle_host_profile::resume_pacing::*` (2),
`affected_refresh::a_sequence_finding_is_cleared_from_its_source_by_the_owners_edit`,
`edit_action_editor::*` (2). All 37 were already recorded slow on this host
before this phase (earlier runs at `d3cca328d`, 31–37 slow per run, at
similar times), so this phase did not introduce them.

One attempt, on the group as one cause: run alone, three of them still took
5.3–6.0 s (`a_misplaced_group_when_stays_unknown` 5.2 s alone, 7.1 s in the
package run), so the test itself is slow. Temporary timing in
`claudine_task_guards::Session` (reverted) showed fixture setup 2 ms,
`initialize` 3.56 s (waiting for DMLS's startup trigger-registry
preparation of Claudine's installed registration bundle), and the first
diagnostics 1.45 s. The schema compiler, SimplifiedSchema, YAML and regex
crates are already optimized in the test profile; what remains is
Darkmatter's own unoptimized registration preparation. The only local lever
found, optimizing the whole `darkmatter` crate in test builds, would slow
every Darkmatter test build and belongs with the active DMLS performance
fixes (`2026-12-04-dmls-hot-paths`, `2026-12-04-dmls-perf-part2`), so no
change was made and no second attempt was taken.

### Narrowed test-input cells

The CI scope calculator over this phase's files
(`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`)
selects `darkmatter`, `tree-hugger`, `tree-hugger-cli`, `test-toolkit`,
`claudine` and `sniff` (`change_class: package`), so no gate could be
skipped. The last three are narrowed test-input cells, run here:

- `sniff` (reads `Cargo.lock`): `cargo_lock_typed_parse_matches_reference_on_workspace_lockfile`,
  `version_index_is_unchanged_by_the_shared_parse`: 2 passed
  (`just test-slice` in `sniff/`).
- `test-toolkit` (reads every source file / `docs/dependencies.md`):
  `ci_workflow_contracts::the_ci_documentation_states_the_implemented_behavior`
  and the `serializer_guard_coverage` binary: 2 passed. The tools area's
  `just test` does not use the slice contract and its argument forwarding
  breaks a parenthesized filterset, so this ran as
  `cargo nextest run -p test-toolkit -E '<the planned filter>'`.
- `claudine` (planned as the whole `claudine::l1` binary because
  `boundary_lint.rs` reads `darkmatter/lib/...` through a helper; it reads
  Darkmatter source files, not the manifest): `just test-slice
  'binary_id(claudine::l1) & test(/^boundary_lint::/)'`: 7 passed. The slice
  builds Claudine's whole area test build, which also shows Claudine and its
  CLI compile with the new dependency.

### Gates

- `just test --no-fail-fast`: `tree-hugger/` 7410 passed; `darkmatter/` 21773
  passed (37 slow, pre-existing, above).
- `just lint`: `tree-hugger/` and `darkmatter/` both exit 0 with no warnings.
- `just check-tier-coverage tree-hugger` and `… darkmatter`: no stranded tests.

### Cross-OS check

Not needed for this phase: it adds no `#[cfg(...)]` or OS-specific code
(the `#[cfg(feature = …)]` gates are Cargo features, the same on every OS) and
changes no path handling, file-system access or process spawning. Left to the
final phase.
