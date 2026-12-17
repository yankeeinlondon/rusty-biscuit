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
    - |-
      Phase 2 scans every Cargo package in the catalog for readers of a changed file, not only the changed packages and their dependents. The plan says to capture the affected packages; a reader of a changed fixture can sit in any package, so limiting the scan would miss it. A cheap pre-filter skips files that spell no recognized root or macro, and the persistent cache makes repeat runs cheap, but a cold run on a large workspace pays for every package. The alternative (changed packages plus dependents only) is a one-line filter in `tree-hugger/lib/src/blast_radius/repository/code.rs` and would drop out-of-package readers from bracket 2's changed-input runs.
    - |-
      Sniff's rename observation is a separate method, `observe_changed_paths_with_renames`, sharing one inner walk with `observe_changed_paths`, so `hug` and every other caller see exactly the same path set as before. The plan allowed either a mode or a method. A rename's `exact` flag compares object ids rather than relying on the absence of a diff. Conflicting edges cannot be produced through real Git, so the join is tested on constructed edges. Folding the mode into the existing method would change one signature and its callers.
    - |-
      Current package ownership in the change ledger is a lexical, component-wise match against Sniff's catalog paths, not Sniff's `PackageOwnershipLookup`, because that lookup probes the file system and would bypass the read-admission callback. Base ownership reads the base tree's manifests for every base side. The local-read admission is asked once per changed path before any probe; Git's own status walk is not gated; a base read failure or a symbolic link is a coverage limit rather than a fatal error. Using Sniff's lookup instead would need it to accept an admission callback.
    - |-
      Lockfile attribution: members are the catalog's Cargo packages under the lockfile's directory; a record whose dependency list changed counts as changed; two members with one name are ambiguous; every unaffected member goes to review when no record changed, when a changed record is reached by no matched member, or when either side fails to parse. A changed `[workspace.dependencies]` entry affects only the members whose edges inherit it. Only the repository root `Cargo.toml` is treated as a workspace manifest; nested workspaces are not modeled. A different policy is local to `blast_radius/repository.rs`.
    - |-
      The strict Cargo manifest loader now rejects shapes it used to accept: `git` together with `path`, `workspace = false`, `optional` inside `[workspace.dependencies]`, and empty `version`, `git` or `registry` strings; the legacy underscore tables (`dev_dependencies`, `build_dependencies`) are a recorded limitation rather than dependencies. All 337 `Cargo.toml` files in this repository still load. Feature flags are not modeled, so every optional edge stays a lead. Relaxing any rejection is a one-branch change in `tree-hugger/lib/src/package/manifest.rs` plus its matrix test.
    - |-
      Cross-package dependents are found one package hop at a time (distance 1), and the consumer package is then re-seeded through the ordinary in-package search for the remaining depth. When re-seeding from an in-package dependent at distance 2 or more, the witness keeps only that dependent's own step, because the ordinary search does not record the steps before it; the default depth 2 is complete. Full witness chains at greater depth need the search's parent links exposed (moderate work in `package/references/evidence.rs` and `search.rs`).
    - |-
      Input-read facts are a new cached analysis section (`Capability::InputReads`, section 9) guarded by its own `INPUT_READS_REVISION`, rather than a bump of the global extractor revision, since the symbol records themselves did not change. Roles add `NonTestRead` (non-test library or binary code, and code only examples or benches compile) beside the plan's `shipped_embed` and `test_read`. `cfg(test)` is matched strictly (the CI planner also accepts `cfg(any(test, …))`), and `repo_root().join("docs")` is kept as an exact path rather than dropped. Switching to a global revision bump or to the CI planner's looser forms touches only `rust/reads.rs` and the cache section.
    - |-
      The export delta reports `AliasRedirected` whenever the declaration behind an exported path changes, even when neither side is a `pub use`, and `VisibilityChanged` when a path appears or disappears while the ledger has a `Modified` change for that declaration. A whole-module `pub use m as alias` is not walked. Phase 3's seam decision consumes these kinds; finer kinds would be an additive change in `package/references/rust/exports.rs` and `blast_radius/witnesses.rs`.
    - |-
      Packages whose owner is not Cargo get ledger rows and an `unsupported_package` coverage entry but no seed evidence, although the in-package search could run for other languages. Version 1 ships Rust runner support only (plan rule 2), so this matches the bracket contract; enabling other languages later is a filter change in `repository/code.rs`.
    - |-
      Phase 3 reaches a test through a Markdown fixture that transcludes a changed file by giving Tree Hugger's `repository_facts` an optional `transclusions` callback. Darkmatter answers it by walking every Markdown file in the checkout that is not ignored and parsing only files whose bytes contain `::file`, then following the static chains backward from each changed path. The matching readers get `ReadEvidence::through` (the chain), and the report gives them witness kind `transclusion`. The plan says to share one captured node map between the documents stage and the test-read transclusions; the two stages each build their own passive graph from the same reader instead. Alternatives: give Tree Hugger every read fact so Darkmatter can follow chains forward from files tests actually read (cheaper on a large repository, but a larger change to Tree Hugger), or share one graph object across both stages (saves a second parse of a few documents). Redo cost: the callback and `through` field stay; only the Darkmatter walk changes.
    - |-
      In bracket 3, when a package's shared interface did not change, each consumer gets a `skipped` entry with reason `seam_unchanged` and no candidates, rather than only a coverage record. A consumer whose code uses nothing from the changed interface gets no entry at all. Alternative: one `dependents` coverage record per package saying the stage did not run. Redo cost: the bracket-3 branch in `darkmatter/lib/src/blast_radius/brackets.rs` and two tests.
    - |-
      Tree Hugger's extra coverage reasons became five new report reasons (`config_limited`, `dependency_edge_limited`, `incomplete_sources`, `provider_not_captured`, `exports_limited`); `unsupported_package` maps to `unsupported_language`. `InvalidBaseReason` gained `incomplete_history` and `multiple_merge_bases` to match Sniff's base failures. Alternative: fold these into existing reasons, losing meaning for the reader. Redo cost: `report.rs`, the mapping in `brackets.rs`, the `invalid-base` template, and the doc tables.
    - |-
      Report columns count characters, but Tree Hugger's spans count bytes. To convert them, the provider reads each test and witness file a location falls in, once and through the read observer. Where the bytes are unavailable, the location's `range` is `null` instead of a byte-based column. Alternative: have Tree Hugger carry character columns. Redo cost: the `text` lookup in `brackets::assemble`.
    - |-
      Authored-entry interpretation in the documents stage. A bare name in a document outside any area or package is `uncheckable-entry` (`scope_unavailable`) rather than malformed. Base-side ambiguity is reported only when its candidates differ from the current side's. A link resolves to its first candidate location only. A path entry naming a directory covers every file below it. Code-span leads need the document to be inside an area or package, so root `docs/` gives none. Duplicate `blast-radius` keys reuse the existing frontmatter loader's diagnostic. Each of these is a small branch in `darkmatter/lib/src/blast_radius/documents.rs`.
    - |-
      Severity of the new events: `malformed-entry`, `missing-symbol`, `ambiguous-symbol`, `missing-path` and every fatal code are errors; `outdated-entry` and `uncheckable-entry` are warnings. Optional detail fields (`path`, `side`, `launch_directory`, `location`) are omitted when they have no value, rather than sent as null. The finding constructors in `findings.rs` are `pub` and re-exported (not `pub(crate)` as briefed) so L1 tests can reach them, and `listing_invalid_diagnostic` is public because the Claudine CLI needs it. Redo cost: `EntryFinding::severity`, two templates, and the re-export list.
    - |-
      Slice allocation takes each candidate's cases whole, nearest rank first. The first candidate that does not fit sets `cutoff_rank`, and nothing after it is taken, so a 214-case family under a cap of 200 selects none of it and reports an overflow of 214. When a run is stale (its `--expect-count` mismatches), that filter and every later one, in every area, run nothing; their cases are reported as pending for bracket 2. `test-slice --expect-count` mismatch exits 3, distinct from refusal (2) and test failure. An empty `BISCUIT_SLICE_MAX_TESTS=` is now refused instead of meaning 200. Alternatives: fill the budget partially from a family; stop only the affected area. Redo cost: the allocation loop and its budget tests in `claudine/cli/src/commands/blast_radius/slices.rs`.
    - |-
      The nextest filter escaping in `claudine/cli/src/commands/blast_radius/slices.rs` is a copy of Tree Hugger's crate-private `exact_argument`, with a comment pointing at it. Making Tree Hugger's helper public would remove the copy but adds a public API to Tree Hugger for one caller. Redo cost: export the helper and delete the copy.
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
    - sniff
    - claudine
    - claudine-cli
message-to-agent: |-
    Phase 3 is done. `darkmatter::blast_radius::blast_radius(&BlastRadiusRequest)` now returns a full version 1 report through `InProcessProvider` (Sniff catalog, Tree Hugger `repository_facts` with the `transclusions` hook, `brackets::assemble`, then `documents::inspect_documents` for `documents`, document coverage and diagnostics). The read observer is still admit-all: `InProcessProvider::observer` is the seam for the caller's read policy (Phase 4). `SymbolCache::configured()` reads the process environment; there is no captured-environment entry point yet.
    Events: eleven `blast-radius/*` codes are registered (`malformed-entry`, `missing-symbol`, `ambiguous-symbol`, `missing-path`, `outdated-entry`, `uncheckable-entry`, `no-checkout`, `invalid-base`, `git-observation-failed`, `invalid-document-root`, `listing-invalid`); `invalid-symbol-query` and `symbol-index-unavailable` are NOT registered yet and belong to Phase 4. `findings::error_diagnostic(&BlastRadiusError)` exists for the expression error projection; nothing calls it yet (the docs mark that path planned).
    Generated artifacts were already regenerated in Phase 3 because registering the events broke 74 Darkmatter tests: after adding Phase 4's events and schema changes, rerun `just user-event-catalog --write` (darkmatter/), root `just shipped-schemas`, then `just user-event-catalog --check`. Two tripwires hard-code counts in `darkmatter/lib/src/user_events/classification.rs` (`prefix` count 241, family count 31, plus the list of codes outside the draft tree) and the `err` golden needs `DARKMATTER_BLESS_REGISTRATION_BASELINE=1`; new codes change all three.
    Slices: `claudine/cli/src/commands/blast_radius/slices.rs` (allocator, `SliceRunner`, `JustRunner`) is test-only until Phase 5 wires `claudine blast-radius select-tests`; remove its `cfg_attr(not(test), allow(dead_code))` then. `just test-slice` has `--list-json` and `--expect-count=<N>` (mismatch exits 3).
    Cross-OS: the WSL guest (build-wsl) and the macOS rig (bolt) are out of disk; Claudine packages could not be cross-checked there in Phase 3 and need the final phase's check after the rigs are cleaned. `just cross-check` cannot pass a filter with parentheses; use `scripts/cross-check.sh <pkg> --os <os> <name-filter>`.
source_files_during_phase_2:
    - sniff/lib/src/filesystem/git/changed_paths.rs
    - sniff/lib/src/filesystem/git/changed_paths_tests.rs
    - sniff/lib/src/filesystem/git/discovery.rs
    - sniff/lib/src/filesystem/git/mod.rs
    - sniff/lib/src/filesystem/git/status.rs
    - sniff/lib/src/filesystem/repo/lockfile/cargo.rs
    - sniff/lib/src/filesystem/repo/manifest_index.rs
    - sniff/lib/src/filesystem/repo/mod.rs
    - sniff/lib/tests/l1/main.rs
    - tree-hugger/lib/src/analysis/counters.rs
    - tree-hugger/lib/src/analysis/coverage.rs
    - tree-hugger/lib/src/analysis/mod.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/mod.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/storage/mod.rs
    - tree-hugger/lib/src/cache/storage/records.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/cache/testing.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/change/mod.rs
    - tree-hugger/lib/src/file/query.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/manifest.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/rust/placement.rs
    - tree-hugger/lib/src/shared/schema_v2/mod.rs
    - tree-hugger/lib/tests/l1/cache_tests.rs
    - tree-hugger/lib/tests/l1/comparison_facts.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/symbols_query.rs
    - tree-hugger/lib/tests/l1/symbols_reexports.rs
    - sniff/lib/src/filesystem/git/observe_renames_tests.rs
    - sniff/lib/tests/l1/cargo_lock_dependencies.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/repository/code.rs
    - tree-hugger/lib/src/blast_radius/witnesses.rs
    - tree-hugger/lib/src/cache/storage/input_reads.rs
    - tree-hugger/lib/src/package/references/evidence.rs
    - tree-hugger/lib/src/package/references/input_reads.rs
    - tree-hugger/lib/src/package/references/rust/dependencies.rs
    - tree-hugger/lib/src/package/references/rust/dependencies/tests.rs
    - tree-hugger/lib/src/package/references/rust/exports.rs
    - tree-hugger/lib/src/package/references/rust/reads.rs
    - tree-hugger/lib/src/package/references/rust/workspace.rs
    - tree-hugger/lib/src/package/references/rust/workspace/tests.rs
    - tree-hugger/lib/tests/l1/blast_radius_repository.rs
    - tree-hugger/lib/tests/l1/blast_radius_witnesses.rs
    - tree-hugger/lib/tests/l1/cargo_dependency_edges.rs
    - tree-hugger/lib/tests/l1/rust_input_reads.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_damaged_alternatives.rs
docs_updated_during_phase_2:
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/symbol-records/file-index.md
docs_created_during_phase_2:
    - tree-hugger/docs/input-reads.md
    - tree-hugger/docs/repository-facts.md
skills_files_updated_during_phase_2:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
source_files_during_phase_3:
    - just/devops.just
    - claudine/cli/src/commands/mod.rs
    - claudine/cli/src/commands/blast_radius/mod.rs
    - claudine/cli/src/commands/blast_radius/slices.rs
    - claudine/cli/src/commands/blast_radius/slices/listing.rs
    - claudine/cli/src/commands/blast_radius/slices/tests.rs
    - claudine/cli/tests/fixtures/blast_radius/nextest-list.json
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/report.rs
    - darkmatter/lib/src/blast_radius/brackets.rs
    - darkmatter/lib/src/blast_radius/documents.rs
    - darkmatter/lib/src/blast_radius/documents_tests.rs
    - darkmatter/lib/src/blast_radius/findings.rs
    - darkmatter/lib/src/markdown/reference/graph.rs
    - darkmatter/lib/src/markdown/reference/mod.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/user-events/blast-radius/ambiguous-symbol/event.md
    - darkmatter/user-events/blast-radius/git-observation-failed/event.md
    - darkmatter/user-events/blast-radius/invalid-base/event.md
    - darkmatter/user-events/blast-radius/invalid-document-root/event.md
    - darkmatter/user-events/blast-radius/listing-invalid/event.md
    - darkmatter/user-events/blast-radius/malformed-entry/event.md
    - darkmatter/user-events/blast-radius/missing-path/event.md
    - darkmatter/user-events/blast-radius/missing-symbol/event.md
    - darkmatter/user-events/blast-radius/no-checkout/event.md
    - darkmatter/user-events/blast-radius/outdated-entry/event.md
    - darkmatter/user-events/blast-radius/uncheckable-entry/event.md
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/blast_radius_brackets.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/blast_radius/repository.rs
    - tree-hugger/lib/src/blast_radius/repository/code.rs
    - tree-hugger/lib/src/blast_radius/witnesses.rs
    - tree-hugger/lib/tests/l1/blast_radius_repository.rs
    - tree-hugger/lib/tests/l1/blast_radius_witnesses.rs
docs_updated_during_phase_3:
    - darkmatter/docs/topics/blast-radius-report.md
    - darkmatter/docs/errors/user-events.md
    - tree-hugger/docs/repository-facts.md
    - docs/testing-strategy.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/tree-hugger/SKILL.md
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

## Phase 2

Started 2026-12-17 from `7300f8361`. The phase's four tasks are split by file ownership:
three parallel subagents (capture: Sniff rename observation, lockfile projection and Tree
Hugger's repository capture; Cargo edges: manifest dependencies, edge map and cross-package
lookup; repository reads: Rust input-read facts), then one subagent for the code evidence
checkpoint (trace runnable witnesses) once all three have landed.

### Extract repository reads

- New public module `tree_hugger::package::references::input_reads` (`package_input_reads(inventory, repo_root, cache) -> InputReadReport`), crate-private extractor `rust/reads.rs`, and a new cached analysis section (`Capability::InputReads`, `SectionKind::InputReads = 9`, `FileSymbolIndex::input_reads`, cache codec `cache/storage/input_reads.rs`, guarded by `INPUT_READS_REVISION`). Facts are stored anchor-relative (`DeclaringFile`, `ManifestRoot`, `RepositoryRoot`, `Listed`) and resolved to repository paths at query time; roles are `ShippedEmbed`, `TestRead`, `NonTestRead`, `Unplaced(reason)`.
- Tests: `tree-hugger/lib/tests/l1/rust_input_reads.rs` (8 tests: embeds beside the declaring file, `cfg(test)` mounting, manifest joins with bindings and `.parent()` hops, repository joins with scoped bindings and listed tables, excluded scratch/dynamic/process/coarse paths, warm-cache rebase in a second checkout with a cache hit, stale section revision recomputed, non-Rust and unrequested cases). Slices: `test(/^rust_input_reads::/)` 8/8; cache/capability neighbors 43/43, 188/188 and 115/115; all under 0.1 s.
- Following helper readers to their tests and the whole-binary fallback are left to the checkpoint task.

### Capture pinned changes

- Sniff: `GitRepo::observe_changed_paths_with_renames(base) -> ChangedPathsWithRenames` (ordinary `ChangedPaths` plus `RenameEdge { stage: Committed|Staged|Unstaged, source, destination, exact }` and joined `ChangedPathMove { base, current }`). Committed edges reuse `committed_rewrites` with copies disabled; staged and unstaged edges come from the status walk's rewrite variants; 50% similarity, 1,000 candidates, filter drivers disabled. Unique chains with a base-only source and a current-only destination join; conflicting or intermediate edges stay unpaired. `observe_changed_paths`/`changed_paths` are unchanged (every rename test also asserts the ordinary path set).
- Sniff: `sniff::filesystem::repo::parse_cargo_lock_dependencies(path, bytes) -> Result<CargoLockDependencies, CargoLockError>`, strict and located; `CargoLock::parse` shares the document parser, whose `name`/`version`/`source` fields became a `LockField` that tells "wrong type" from "absent". Lenient version enrichment is unchanged.
- Tree Hugger: `tree_hugger::blast_radius::repository_facts(RepositoryRequest) -> RepositoryFacts` in `blast_radius/repository.rs`: the all-path change ledger (`LedgerRow` with both sides, current and base `PackageOwner`, `LedgerChangeKind`, `FileAnalysisStatus`, declaration changes), lockfile and workspace-manifest `BuildInputChange` attribution, typed `CoverageEntry` rows, the shared `current_reads` byte map and base blobs, and a `LocalReadObserver` (admission before any probe, observation after). Supporting: `StatusPolicy::Repository`, `ChangedCheckout::moves()`, `package::capture::capture_repository`, `WorkCounters::changed_base_pins`; `compare_changes` is now preflight plus `compare_pinned`, unchanged for `hug`.
- Tests: Sniff unit tests `filesystem::git::changed_paths_tests::observe_renames::*` (9), Sniff l1 `cargo_lock_dependencies::*` (11), Tree Hugger l1 `blast_radius_repository::*` (5, including `one_report_pins_once_and_reads_each_current_file_once` and `a_refused_path_is_never_probed_and_keeps_its_row`). Slices green in both areas (rename 9/9, lockfile+changed paths 82/82, lockfile/manifest index 200/200, compare/capture 46/46, blast radius 115/115 and 104/104, `hug` changed/blast 90/90); all under 0.1 s.
- Not done here: tracing `[workspace.dependencies]` changes to the members they reach; a changed workspace `Cargo.toml` leaves every non-owner member in review.

### Resolve Cargo edges

- `CargoManifest` gained `dependencies`, `workspace_dependencies` and `dependency_limits` (`CargoDependency { key, package, renamed, kind, target, source, optional, features, pointer, location }`, `CargoDependencyKind`, `CargoDependencySource`), loaded strictly. Newly rejected shapes: `git` with `path`, `workspace = false`, `optional` in `[workspace.dependencies]`, empty `version`/`git`/`registry`. All 337 `Cargo.toml` files in the repository still load.
- `package/references/rust/dependencies.rs`: manifest-keyed `DependencyEdges` with typed `EdgeLimitation`s (optional, target-conditional, registry, Git, outside-checkout, missing workspace entry, patch, replace, …); only an unconditional in-checkout path edge proves.
- `package/references/rust/workspace.rs`: `cross_package_references(&CrossPackageRequest) -> Vec<CrossSeedDependents>`, resolving a consumer's alias to the provider's exported item through proven `pub use` chains (two hops and redirects), with base edges for removed exports and surviving current sites as dangling evidence. Resolver: `Res::Extern(ExternTrail)`, `lookup::FOREIGN`/`exported_path`, `PackageResolver::as_rust()`.
- Tests: l1 `cargo_dependency_edges::*` (7), unit `package::references::rust::dependencies::tests::*` (8) and `package::references::rust::workspace::tests::*` (6), 21/21, slowest 0.06 s. Regression slices green: `resolution_rust::` 175, `resolution_rust_self_types::` 157, `manifest_loaders::` 158, `package::references::` 40, `blast_radius::` 106, `blast_radius_tests::` 32, `resolver_tests::` 13.

### Trace runnable witnesses (code evidence checkpoint)

- `repository_facts` now runs a code stage (`blast_radius/repository/code.rs`) and returns `packages: Vec<PackageEvidence>` (changed Cargo packages and their in-checkout dependents, each with an export delta `ExportChange`/`ExportLimit`), `seeds: Vec<SeedEvidence>` (per changed declaration: `WitnessedTest`s with `WitnessKind`, `Proof` ordered `changed_test`, `established`, `resolved`, `name_only`, distance, witness steps with package crossings, current placement; cross-package `PackageDependent`s; `SearchGaps`), and `reads: Vec<ReadEvidence>` (readers of changed paths on the current or base side, role, tests reached from the reading helper, `BinaryLead`s with an exact nextest binary filter). New coverage reasons: `DepthTruncated`, `ConfigLimited`, `DependencyEdgeLimited`, `IncompleteSources`, `ProviderNotCaptured`, `UnsupportedPackage`, `ExportsLimited`. A changed `[workspace.dependencies]` entry now affects only the members whose edges inherit it.
- New modules: `blast_radius/witnesses.rs` (public types), `package/references/evidence.rs` (cross-package walk; a consumer is re-seeded through the in-package search for the remaining depth), `package/references/rust/exports.rs` (library export view); `inventory::capture_observed` routes package captures through the observer.
- Tests: l1 `blast_radius_witnesses::*` (9): depth 1 with the truncated frontier marked, depth 2 in and across packages through a renamed alias, changed test at distance zero, a helper reached by three tests, a deleted input attributed through current and base readers, a whole-binary lead, the export delta (added and redirected paths, not a body edit), workspace-dependency attribution, and package sources read once through the observer. Regression slices: `blast_radius::|blast_depth::` 110, `blast_radius_tests|placements|reads` 104, `hug` changed/blast 90, repository/edges/reads/placement 49; slowest 0.13 s. One failure on the way (`one_report_pins_once_and_reads_each_current_file_once`: the stage read the workspace `Cargo.toml` with no Cargo members in the catalog) was fixed in the code, not the test.
- Known limits recorded for Phase 3: no cross-package file fallback for ownerless consumer sites; a whole-module `pub use m as alias` is not walked by the export view; only the root `Cargo.toml` is treated as a workspace manifest; `EvidenceSite.route` paths are absolute identities.

### Gates and verification

- Gate check: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` gave `packages: ["sniff", "tree-hugger", "test-toolkit", "darkmatter"]`, `change_class: package`. The gates ran. (Darkmatter is scheduled because `shipped_schema_corpus` reads `sniff/docs`; test-toolkit gets a lint row only.)
- Bracket 1: not narrowed through `hug blast-radius`; each change was large and spread over many declarations, so the subagents' targeted slices (listed per task above) stood in for it.
- Bracket 2: `tree-hugger/` `just test --no-fail-fast` 7,453 passed, none at or above 5 s; after the slow-test splits below, 7,459 passed, none slow. `sniff/` `just test --no-fail-fast` 4,000 passed, none slow. `just lint` clean in both areas. `just check-tier-coverage` passes for tree-hugger and sniff.
- Bracket 3: the seam changed (new public API in both packages, new public fields on `CargoManifest`). Outside the two areas, only Darkmatter uses Tree Hugger (its `blast_radius_report` test, through unchanged types), and no other package uses the changed Sniff items (`git grep`). Ran `package(darkmatter) & test(/^blast_radius_report::/)` 10/10 (also proves Darkmatter compiles against the Core-only build) and `package(darkmatter) & test(/^shipped_schema_corpus::/)` 27/27.
- Cross-OS (required: the phase changes path handling, file reading and Git observation). `just cross-check` per package, the three OSes concurrently:
  - Windows (build-win): tree-hugger 4,456 passed, then 4,461, then 4,462 after the splits; sniff 2,891 passed; Darkmatter `blast_radius_report::` + `shipped_schema_corpus::` 37/37.
  - WSL2 (build-wsl): tree-hugger 4,462 passed (twice); sniff 2,983 passed; Darkmatter slice 37/37.
  - macOS (bolt): tree-hugger 4,461 passed; sniff 3,007 passed; Darkmatter slice 37/37.
  - No failing tests on any OS. Two environment problems on the way, neither a test failure: `just cross-check` splits a filter expression with spaces (both locally and in the remote recipes), so the Darkmatter slices ran through `scripts/cross-check.sh` with plain nextest name filters (`blast_radius_report:: shipped_schema_corpus::`); and the WSL rig ran out of disk space while the Windows build ran on the same host, fixed by `just sweep build-wsl` and a rerun.
- Slow tests (two-attempt rule):
  - `resolution_rust::cargo_target_{binaries,examples,benchmarks}` (Windows 5.25–5.47 s in the package run; 0.2 s on Linux), `resolution_damaged_alternatives::a_named_route_around_damage_and_a_competing_export_keep_their_results` (Windows 5.88 s; recorded at 6–9 s on Windows before this phase), and `resolution_rust::cargo_build_selection_controls_live_and_pinned_module_placement` (Windows 5.72 s in one run). All existed before this phase and build several committed Git fixtures in one loop, which is cheap on Linux and costly on Windows. Attempt 1 split each loop: the Cargo-target helper into `cargo_target_kind_edition_matrix` and `cargo_target_kind_discovery` (new tests `cargo_target_*_discovery`, all four kinds), the damaged-alternatives test into `…_ts` and `…_js`, and the build-selection test into unchanged-setting and changed-setting halves. Same cases, same assertions. After: Windows package run 1.9–4.3 s each and none at or above 5 s in the whole tree-hugger run; Linux 0.12–0.32 s.
  - `darkmatter::shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower`: Windows 5.27 s in the narrowed slice (recorded at 6.2 s before this phase; Linux 1.3–3.3 s). Darkmatter is unchanged by this phase; no attempt made.
  - The first Windows tree-hugger run reported 14 tests at or above 5 s while the WSL build shared the host; the reruns reported 4 and then 1 (above), so the other ten were load-sensitive.

## Phase 3

Started 2026-12-17. Work split across four parallel subagents with disjoint files:

- slices: `just/devops.just` list mode and `claudine/cli/src/commands/blast_radius/slices.rs`
- documents: passive reference graph mode and `darkmatter/lib/src/blast_radius/documents.rs`
- events: `blast-radius/*` user-event registration and `darkmatter/lib/src/blast_radius/findings.rs`
- brackets: `darkmatter/lib/src/blast_radius/brackets.rs`, the in-process provider, and Tree Hugger's transclusion hook

### What landed

- **Slice listing (`just/devops.just`, Claudine CLI).** `test-slice` gains `--list-json` (prints the nextest JSON listing under the host lock and exits 0 whatever the count) and `--expect-count=<N>` (exits 3 and runs nothing when the fresh listing does not select exactly N tests). `BISCUIT_SLICE_MAX_TESTS` and `--expect-count` must be positive decimals ≤ 4294967295, checked before the build; an empty cap is now refused. The recipe uses `[positional-arguments]` and Bash arrays. `claudine/cli/src/commands/blast_radius/slices{.rs,/listing.rs}` holds the strict nextest-listing decoder (typed `reason()`/`location()` errors for `blast-radius/listing-invalid`), the allocator (union filters per launch directory, 8 KiB split, global dedup by manifest/target/runtime name, one global budget, absent selectors, unlistable areas) and the `SliceRunner` execution seam that re-lists before running. The real listing was captured with cargo-nextest 0.9.140 from a throwaway two-package workspace (colliding `integration` binaries, a parameterized family, ignored and unbuilt tests) and frozen as `claudine/cli/tests/fixtures/blast_radius/nextest-list.json` with a `@WORKSPACE@` placeholder. The `select-tests` command is wired in Phase 5, so the module carries `cfg_attr(not(test), allow(dead_code))`.
- **Documents (`darkmatter/lib/src/blast_radius/documents.rs`, `markdown/reference/graph.rs::passive`).** A passive reference-graph mode reads supplied bytes, keeps offsets, and follows only local static `::file` edges. `inspect_documents` scans default or explicit roots, lists links, transclusion chains and uniquely matched qualified code spans to changed paths/declarations, and checks every authored `blast-radius` entry on both sides (malformed, missing, ambiguous per side, outdated, uncheckable). `transcluding_documents` gives the reverse static chains for test reads.
- **Events.** Eleven `blast-radius/*` codes are registered (six authored findings, four fatal errors, `listing-invalid`) with templates, classifications, producer contracts and the located-position guard; `findings.rs` builds them.
- **Report assembly (`brackets.rs`, provider in `mod.rs`).** `blast_radius()` and `InProcessProvider` map `RepositoryFacts` into changes, the three brackets with seam decisions, and coverage; the provider wires `transcluding_documents` into Tree Hugger's new `RepositoryRequest::transclusions` hook (readers then carry `ReadEvidence::through`) and fills `documents`, document coverage and diagnostics from `inspect_documents`. The orchestrator did this wiring and added `blast_radius_brackets::documents_and_transcluded_test_reads_come_from_the_same_report` (a default-root doc linking a changed fixture, a stale `path#Name` entry, and a test embedding an unchanged page that `::file`-transcludes the changed fixture, reached with a `transclusion` witness).
- **Regenerated artifacts.** Registering the events made the shipped schemas stale, which failed 74 Darkmatter tests in the first full run (66 `shipped_artifacts`, 6 `prepared_trigger_bundles`, the `err` registration golden, `claudine_registration_load_does_fixed_work` at 36 validator compiles instead of 22, two classification tripwires). The plan places regeneration in Phase 4; it was done here because the phase cannot end red: `just user-event-catalog --write` (darkmatter), root `just shipped-schemas` (regenerated darkmatter and claudine `shipped.json` and `globals.lifecycle.json`), `DARKMATTER_BLESS_REGISTRATION_BASELINE=1` for `err.json`, and the two tripwires in `user_events/classification.rs` (prefix count 229 → 241, family count 30 → 31, the eleven codes listed beside the other codes outside the draft tree). Phase 4 must rerun the same sequence after its own changes.
- **Docs.** `darkmatter/docs/topics/blast-radius-report.md` (provider, brackets, seam, coverage, documents; stale **planned** markers removed), `darkmatter/docs/errors/user-events.md` (the new codes; the expression path stays **planned**), `tree-hugger/docs/repository-facts.md` (the hook), `docs/testing-strategy.md` (`--list-json`, `--expect-count`, number rules).

### Requirement-to-test mapping

- Passive inspection (roots, explicit/implicit references, glob, `path#Name`, module descendants, qualified spans, malformed shapes, removed/moved, per-side ambiguity, missing/unreadable, ignored targets, outside reads, cycles, read-through-transclusion): `darkmatter/lib/src/blast_radius/documents_tests.rs` (16) and `markdown::reference::graph::passive_tests` (3).
- Events: `darkmatter/lib/tests/l1/blast_radius_events.rs` (10), `error_contract_domains::blast_radius_reasons_are_the_rust_tokens`, the located-diagnostic guard.
- Brackets/seam/coverage/build inputs/fatal mapping/byte stability: `darkmatter/lib/tests/l1/blast_radius_brackets.rs` (8 incl. the end-to-end documents test); Tree Hugger hook: `blast_radius_repository`/`blast_radius_witnesses` (new transclusion test).
- Listing decoder, allocator, budgets (214-case family, 2×130 areas), ignored/unbuilt, overlap, 8 KiB split, zero-launch counter, recompute after a build change, slice-limit inputs: `claudine/cli/src/commands/blast_radius/slices/tests.rs` (35 on Linux, plus one Windows-only). Recipe modes: manual smoke runs (bad caps refused before build with exit 2; `--list-json` exit 0 for 0, 1 and 9,560 matches; `--expect-count` mismatch exit 3, match runs).

### Gates (Linux)

- Bracket 1/2: Darkmatter `just test --no-fail-fast`: first run 74 failed (all the stale-artifact group above); after regeneration 21,811 run, 0 failed. Tree Hugger: 7,460 passed, none slow. Claudine: 18,291 run, 0 failed.
- Bracket 3: the seam changed (new exports, new event codes, regenerated shipped schemas). Narrowed dependents: Simplified Schema `shipped_corpus` (embeds `classification.yaml`) 5/5 passed via `BISCUIT_TEST_NARROW` (the area has no slice support); Test Toolkit's `shipped_schemas_coordinator_contracts` uses fake generators and reads none of the changed files. No other Darkmatter dependent references the changed APIs, catalog or artifacts (searched).
- `just lint`: darkmatter, tree-hugger, claudine all pass. `just check-tier-coverage darkmatter tree-hugger claudine`: 0 stranded. `just check-test-interrupts`: 36 areas pass; `tools/evidence-store` and `tools/test-audit` fail, both pnpm/vitest areas whose `test` goes through `_test_run_scope`, which this change does not touch.
- `affected_scope.py` over the working tree: packages claudine, claudine-cli, darkmatter, sniff, tree-hugger, test-toolkit, darkmatter-cli, darkmatter-lsp, simplified-schema; gates were not skippable.
- Process notes: the four subagents were launched in the background (the tool default) rather than the foreground; the orchestrator waited for every one before integrating. The slices subagent ran `rustfmt` (not `cargo fmt`) on its own new files only.

### Slow tests (Linux)

- Darkmatter: 38 `darkmatter-lsp` tests at 5.0–7.6 s in the package run (e.g. `registered_error_codes::container_events::reads::task_file` 7.6 s, `claudine_task_guards::task_guards_group` 7.2 s; alone 5.9 s and 5.0 s). All load Claudine's registration in DMLS. The slow-test history records the same group at 5–8 s at `d3cca32` and `9f7c3df`, before this phase. Attempt 1 (diagnosis): the first full run was additionally slowed by the stale `shipped.json` (registration fell back to uncached preparation, 36 vs 22 validator compiles); regenerating fixed that, and the remaining durations match the pre-phase records. DMLS code is not changed by this phase; no second attempt.
- Claudine: 1,005 tests at ≥ 5 s (987 `claudine-cli`, 18 `claudine`) in a 28-minute run while the host load average stayed at 14–18 from other work. Earlier full runs on this host recorded 545–1,022 per run, so the count is within the established range; none is in code this phase changed. No attempt made.
- Tree Hugger: none.

### Cross-OS check

Required: this phase adds file-system walks and path resolution (`documents.rs`) and process spawning (the slice runner, the `test-slice` recipe). One concurrent `just cross-check <package> --os <os>` process per OS, packages in turn: tree-hugger, darkmatter, claudine, claudine-cli, then Simplified Schema's `shipped_corpus` (bracket 3).

| OS | Ran | Failed | Not run |
| --- | --- | --- | --- |
| Windows (build-win) | tree-hugger 4,463; darkmatter 15,470; claudine 8,296; claudine-cli 8,132; simplified-schema `shipped_corpus::` 5 | 0 | — |
| WSL (build-wsl) | tree-hugger 4,469; darkmatter 15,560 | 0 | claudine, claudine-cli, simplified-schema: the guest's disk is full (8 MiB free of 264.7 GiB); `just sweep build-wsl` failed and `cross-check-refresh` found nothing it may remove |
| macOS (bolt) | tree-hugger 4,468; darkmatter 15,561 | 0 | claudine, claudine-cli, simplified-schema: the volume is full (6.1 GiB free of 1,858 GiB, 99% used; 769 GiB is the owner's primary checkout and 109 GiB an idle clone with uncommitted work, which an agent must not delete). `just sweep bolt` reclaimed nothing usable |

No test failed on any OS; the WSL and macOS gaps are disk space on the rigs, left for the final phase's cross-OS check after the rigs are cleaned. `just cross-check` cannot pass a filter expression containing parentheses (`syntax error near unexpected token '('`), so the Windows Simplified Schema leg ran through `scripts/cross-check.sh simplified-schema --os windows shipped_corpus::`.

Slow tests on other OSes (recorded by the recipe, per package run):
- Windows: tree-hugger 21 (the WSL build shared the host; Phase 2 saw the same load effect), darkmatter 4: `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` 6.1 s (pre-existing, 5.3–6.2 s in Phase 2), and `user_event_catalog::{embedded_templates_equal_their_sources_and_share_their_detail_entry 7.5 s, builtin_error_codes_equal_the_uncached_source_catalog_for_each_host 6.3 s, every_template_refuses_an_unread_detail_declaration 5.9 s}` (Linux 3.4–3.6 s). Attempt 1 (diagnosis): their time is one full uncached parse of the template catalog, linear in template count; this phase added 11 of 186 templates (~6%). No code change; the remedy is in catalog preparation, outside this phase. claudine 34, claudine-cli 2,338 (Windows process-spawn cost; not code this phase changed).
- WSL: tree-hugger 1, darkmatter 28. macOS: none recorded.
