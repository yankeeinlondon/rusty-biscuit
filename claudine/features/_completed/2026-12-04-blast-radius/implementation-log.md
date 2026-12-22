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
      Slice allocation fills the budget one exact runtime case at a time, nearest candidate rank first and in listing order within a candidate. A 214-case family under a cap of 200 contributes 200 cases and leaves 14; `cutoff_rank` names the first omitted case's candidate, which may be partly selected. The test-only execution seam leaves a stale filter and every later filter pending for bracket 2; `test-slice --expect-count` mismatch exits 3, distinct from refusal (2) and test failure. An empty `BISCUIT_SLICE_MAX_TESTS=` is refused. Correction, 2026-12-18: the earlier whole-candidate allocation statement no longer described the implementation after the first review's repair. Verified by the passing 214-case, whole-binary, two-area, overlap, and split-filter tests in the Claudine review slice.
    - |-
      The nextest filter escaping in `claudine/cli/src/commands/blast_radius/slices.rs` is a copy of Tree Hugger's crate-private `exact_argument`, with a comment pointing at it. Making Tree Hugger's helper public would remove the copy but adds a public API to Tree Hugger for one caller. Redo cost: export the helper and delete the copy.
    - |-
      The symbol functions (`get_symbols`, `find_symbol`, `get_public_symbols`) use Darkmatter's `SymbolIndex` adapter over Tree Hugger's published scope inventories in the existing `package` and `file` tables. Refresh captures current sources and publishes their complete path-to-analysis mapping; stored-only editor queries read that publication without a directory listing or source read. Commands refresh `get_symbols` and `find_symbol`; advisory public names reuse a publication verified within one hour. The broader database layout 2 remains planned. Correction, 2026-12-18: the earlier statement that this path had no persistent scope index and used `query_stored` per file was obsolete after the first review's repair. Verified by `blast_radius::tests::publication` expression tests, the editor suggestion tests, and Tree Hugger's inventory and transaction tests.
    - |-
      The symbol functions are registered as ordinary `Listing` reads, not a new "indexed" read kind as plan rule 11 suggests. The read gate already admits each listed file individually (`admits_listed`), and invalidation already runs through the recorded file and listing observations, so no grant or approval code needed to tell them apart. A consequence: a refused file is silently left out of the answer rather than failing the call. That is why `read_gate_tests` exempts these three functions from its "a refusal is a typed error" check. Adding the variant later touches `ReadKind`, the gate's match arms, `cli/src/approval.rs`, and the three bindings.
    - |-
      `blast_radius()` option-shape errors (unknown key, depth 0, explicit null) use the ordinary `expression/arguments/*` codes; only failures of the report itself carry `blast-radius/*` codes. Binding failures of a symbol query are refined into `blast-radius/invalid-symbol-query`. The shared argument binder converts numbers to text, so `document_roots: ["docs", 1]` binds as `["docs", "1"]` instead of being rejected, and `{name: 1}` likewise. Rejecting them needs a stricter string type in SimplifiedSchema. A failed call keeps the legacy record code `dm.expression.evaluation_failure`, while its classified event (what `err.code` reads) is the `blast-radius/*` code.
    - |-
      An additive registered member may not type a key `md` owns: it is refused with the new reason `additive_owned_key`. This is the implementer's reading of plan rule 12's "host-only side effects". Alternative: drop the rule (about 30 lines and one test). Additive members ride on host selection (`Selected.additive`, `SchemaLayers.additive`), and `RegisteredTrigger::identifying` became an `Option`; a separate collection API was the alternative, a medium redo. `md schema triggers` lists additive members only inside the selected host's trace.
    - |-
      When the `blast-radius` member's slot cannot be resolved (no slot session, a dry run, or an unapproved read), the additive layer drops its suggestions and leaves an ordinary string, rather than failing with `UnresolvedSlots`. This applies only to additive layers whose slots feed nothing but `suggest(...)`. Root triggers and `$schema` templates keep failing as before. Without it, every Claudine prompt or skill with a `blast-radius:` key failed Claudine's pre-launch check. Widening it means calling the same helper from `resolve_template`.
    - |-
      Slot resolution keys keep the whole document context (which already includes the document's path) plus the new scope, so two documents in the same package do not share a resolved suggestion list. What they share is the per-command symbol index. Sharing resolved lists by scope would need re-keying slots that have a defining file: moderate work with real risk for inline slots. DMLS's `SlotUse` was not given a separate scope field, because the editor already passes the document's context to the session that derives the scope.
    - |-
      To let Claudine's compiled-in `blast-radius` member resolve, embedded template payloads now resolve from their bundle location. A slot reference to a listed member of an embedded bundle is read from the verified compiled-in bytes without asking the read gate (`simplified-schema/lib/src/slots/reads.rs`). An unlisted sibling is refused as "no listed member", and no virtual `<bundle>/…` path is ever probed on disk. Installed bundles still need grants. Alternative: keep asking the gate and teach Darkmatter's gate about virtual paths; that is still a question nobody can approve. Undo: two early returns in `reads.rs`.
    - |-
      Three Claudine preflight scaling tests count expression parses with a process-wide counter. Loading the memoized Claudine host profile now parses the `blast-radius` member's slot expression once per process, so those tests load the profile before taking their snapshot; their formulas are unchanged. The alternative was to store prepared template payloads in Claudine's shipped artifact so loading parses nothing, which needs a new wire format.
    - |-
      `blast_radius` and `get_public_symbols` became lifecycle bare verbs, and all four functions became lifecycle verbs, because the generator projects every value-accepting catalog function. A lifecycle step `- blast_radius` therefore computes a report. Excluding them would need a generator exclusion list, which does not exist today.
    - |-
      Phase 6 measured the report but did not make it faster. On this repository a two-file comparison takes about 18 seconds in a release build with a warm cache (the small test workspace takes about 55 milliseconds). Most of the time goes to scanning every Rust package for files its tests read, and building each package's test placements, before anything is matched to the changed files; the rest goes to walking the document folders for `::file` chains, which happens even with `--no-documents`, and to the reference search. The plan asked for a sample, not a speed target, and the docs make no timing claim. Alternative: in this phase, (a) match each package's file reads to the changed paths before building its placements, and (b) skip the document walk when no test reads a Markdown file. Both are additive changes inside Tree Hugger and Darkmatter. Nothing here would need redoing.
    - |-
      Every finding in a report carries the time it was made (`at`), because findings use Darkmatter's standard diagnostic record. Two runs over the same change are therefore equal except for those timestamps. The Darkmatter report page says the same facts serialize to the same bytes, and that holds only for reports without findings. I kept the shared record format and documented the difference on the Claudine page. Alternative: leave `at` out of report findings, or fix it to one value, so whole reports compare byte for byte. That changes one serializer and the parity tests, and makes report findings differ from every other Darkmatter diagnostic.
    - |-
      Published symbol queries list no source directory and read no source file. Refresh is the separate operation that captures current sources and republishes the scope. Correction, 2026-12-18: the earlier claim that every warm query still walked and read the package described the pre-repair adapter. The current expression publication tests measure zero `SymbolScopeListing` and `SymbolSourceRead` work on warm queries; the editor warm-completion test independently confirms the same result.
    - |-
      The internal test-scope prompt now makes `claudine blast-radius select-tests` the main tool for bracket 1, and keeps `hug blast-radius` as the fallback when the installed `claudine` lacks the command. Alternative: keep `hug` as the main tool and mention the Claudine command as optional. This is safer while installed binaries lag behind the repository, but agents then would not get the shared 200-test budget or exact filters. Reverting means rewriting one section of `prompts/_test-scope.md`.
    - |-
      The `use-claudine` caller skill summarizes `claudine blast-radius` in its own words in `cli.md`, rather than pulling in the canonical page with `::file`. The canonical page is mostly long sample output, which would roughly double that file. Alternative: transclude sections of `claudine/docs/topics/blast-radius.md` so the skill cannot drift from it. That means splitting the page into includable files, or including all of it, and then republishing.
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
    - |-
      `claudine blast-radius` accepts repeatable `--document-root <DIR>` options, as the spec requires. `--no-documents` supplies an empty root list and conflicts with explicit roots. `select-tests` takes these report flags after the subcommand. Correction, 2026-12-18: the earlier `--root` spelling and assertion that the plan specified no flag were inaccurate for the current implementation and contract. Verified by the passing CLI root-option tests and the clap definition; the topic page, caller skill, and completion expectations use `--document-root`.
    - |-
      An unusable `BISCUIT_SLICE_MAX_TESTS` makes `select-tests` exit 2 (invalid usage), checked before the report is computed and before any `just` starts. The plan says only that it is refused before the build. Exit 1 (setup failure) is the alternative; changing it is one constant and the `select_tests_refuses_an_unusable_budget_as_a_usage_error` cases.
    - |-
      The command's local reads use Darkmatter's admit-all read observer. Claudine has no file-read gate outside schema slots, and an ordinary composition's `blast_radius()` has none either, so the CLI and the expression read the same files (the parity tests rely on that). The alternative is to project the user's `permissions.file-read` into an observer for the CLI too, which would then also have to apply to compositions to keep parity.
    - |-
      The CLI locates Tree Hugger's database through a new `InProcessProvider::configured_from(&RequestSnapshot)` in the Darkmatter library (`TREE_HUGGER_DB` from the captured environment relative to the launch directory, else the captured home), instead of giving `claudine-cli` a direct `tree-hugger` dependency. When neither locates a database the report runs uncached. Moving it is a small refactor of one constructor.
    - |-
      `select-tests` only lists and allocates (`just test-slice … --list-json`) and prints the slice plan; it never runs tests. The Phase 3 `execute` path (run each exact filter with `--expect-count`, pending cases on a stale plan) stays test-only with narrow dead-code allowances, because the test-scope prompt runs `just test-slice` itself. A `--run` flag on `select-tests` is the alternative; it would wire `execute` and `JustRunner::run`.
    - |-
      Human output redirected to a file or pipe is plain and unwrapped (no 80-column wrap), so a long nextest filter is never split across lines; `COLUMNS`/`TERM_WIDTH` still force a width. `claudine doctor` wraps at 80 when redirected. Wrapping would make copied filters wrong.
    - |-
      Background refresh may store individual analyses as it works, but readers see a scope only through an atomically published whole inventory. A stale publisher cannot replace a newer publication. A deletion, rename, or revert can change the publication even when no file needs new analysis. Failed, canceled, and unstored refreshes do not mark a scope verified; verified scopes are refreshed again on relevant changes. Correction, 2026-12-18: the earlier partial-index and analyzed-only publication statements were obsolete after the first review's repair. Verified by Tree Hugger's transaction/supersession tests, the deletion-with-zero-analysis test, and DMLS refresh-state and create/edit/rename/delete tests.
    - |-
      A document in a package refreshes its whole area's symbols, because a package-scoped suggestion must also be unique in the area (rule 11); one refresh then serves sibling packages. The alternative is a package-only refresh plus a second area pass, which costs more work per document open.
    - |-
      A schema slot defined in a file outside the checkout (an installed host's registration member under the home directory) used to evaluate in an invalid context, so every read it made was refused regardless of `permissions.file-read`, and `get_public_symbols()` could never suggest anything from an installed Claudine bundle. `slots/evaluator.rs::slot_context` now falls back to the trusted-external context that composition already uses for such files; reads are still judged by the user's `permissions.file-read`. This widens what a registered host's slot template can read. Reverting it restores the refusal and leaves installed-host suggestions empty.
packages:
    - tree-hugger
    - tree-hugger-cli
    - darkmatter
    - sniff
    - claudine
    - claudine-cli
    - simplified-schema
    - darkmatter-cli
    - darkmatter-lsp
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
source_files_during_phase_4:
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/generated/globals.lifecycle.json
    - claudine/lib/generated/shipped.json
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - claudine/lib/tests/l1/claudine_identification.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/registration/action.yaml
    - claudine/registration/blast-radius.yaml
    - claudine/registration/lifecycle-events.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/tests/l1/compose_additive_suggestions.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/lib/generated/shipped.json
    - darkmatter/lib/src/blast_radius/documents.rs
    - darkmatter/lib/src/blast_radius/findings.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/passive.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/output/command/data.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/preparation_memo.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/schemas/slots/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/user_events/catalog.rs
    - darkmatter/lib/src/user_events/classification.rs
    - darkmatter/lib/src/user_events/classification_table.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/src/user_events/embedded_templates.rs
    - darkmatter/lib/src/user_events/producer_contracts.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/err.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/fixtures/user_event_gallery.md
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/blast_radius_functions.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/host_template_bundle_scope.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/main.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/registration/partials/classification.yaml
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/blast-radius/git-observation-failed/event.md
    - darkmatter/user-events/blast-radius/invalid-base/event.md
    - darkmatter/user-events/blast-radius/invalid-document-root/event.md
    - darkmatter/user-events/blast-radius/invalid-symbol-query/event.md
    - darkmatter/user-events/blast-radius/no-checkout/event.md
    - darkmatter/user-events/blast-radius/symbol-index-unavailable/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve/bundle.rs
    - simplified-schema/lib/src/slots.rs
    - simplified-schema/lib/src/slots/pending.rs
    - simplified-schema/lib/src/slots/reads.rs
    - simplified-schema/lib/src/slots/substitute.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/triggers/mod.rs
    - simplified-schema/lib/tests/l1/dynamic_slots.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/registration_mode.rs
    - simplified-schema/schemas/schema-trigger.yaml
    - tree-hugger/lib/src/cache/database.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/tests/l1/symbols_cache.rs
docs_updated_during_phase_4:
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/errors/user-events.md
    - darkmatter/docs/topics/blast-radius-report.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/slots.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - tree-hugger/docs/library.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/schema-documents.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
source_files_during_phase_5:
    - claudine/cli/src/args.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/telemetry.rs
    - claudine/cli/src/commands/help.rs
    - claudine/cli/src/commands/blast_radius/mod.rs
    - claudine/cli/src/commands/blast_radius/render.rs
    - claudine/cli/src/commands/blast_radius/slices.rs
    - claudine/cli/src/completion/root_menu.rs
    - claudine/cli/src/completion/engine/tests.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/blast_radius_command.rs
    - claudine/cli/tests/l1/completion_cli.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/l1/snapshots/l1__wrap_basics__help_lists_wrapper_subcommands.snap
    - claudine/cli/tests/l1/snapshots/l1__blast_radius_command__the_redirected_human_report_with_a_finding_and_a_limited_search.snap
    - claudine/cli/tests/level2/main.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - darkmatter/lib/src/blast_radius/mod.rs
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/symbol_jobs.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/symbol_suggestions.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
docs_updated_during_phase_5:
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/blast-radius-report.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/darkmatter/dmls.md
source_files_during_phase_6:
    - claudine/cli/src/commands/blast_radius/render.rs
docs_updated_during_phase_6:
    - claudine/README.md
    - claudine/docs/cli/index.md
    - claudine/docs/topics/schemas.md
    - claudine/docs/topics/composition.md
    - darkmatter/docs/topics/blast-radius-report.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cli.md
    - docs/testing-strategy.md
    - prompts/_test-scope.md
docs_created_during_phase_6:
    - claudine/docs/topics/blast-radius.md
skills_files_updated_during_phase_6:
    - .claude/skills/os/build-hosts.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/claudine/cli-commands.md
    - .claude/skills/tree-hugger/SKILL.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
source-code:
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
    - darkmatter/lib/tests/l1/blast_radius_brackets.rs
    - darkmatter/lib/tests/l1/blast_radius_events.rs
    - darkmatter/lib/tests/l1/context_construction_guard.rs
    - darkmatter/lib/tests/l1/error_contract_domains.rs
    - darkmatter/lib/tests/l1/located_diagnostic_guard.rs
    - claudine/cli/tests/l1/snapshots/l1__context_command__context_expressions_function_order_snapshot.snap
    - claudine/lib/src/composition/schema/bundle.rs
    - claudine/lib/src/composition/schema/shipped.rs
    - claudine/lib/src/composition/sequence/preflight/tests/scaling.rs
    - claudine/lib/tests/l1/additive_registration.rs
    - claudine/lib/tests/l1/claudine_identification.rs
    - claudine/lib/tests/l1/claudine_schemas_embedded.rs
    - claudine/lib/tests/l1/main.rs
    - claudine/registration/action.yaml
    - claudine/registration/blast-radius.yaml
    - claudine/registration/lifecycle-events.yaml
    - darkmatter/cli/schemas/output/schema-triggers.yaml
    - darkmatter/cli/src/commands/schema/about.rs
    - darkmatter/cli/src/commands/schema/triggers.rs
    - darkmatter/cli/tests/l1/compose_additive_suggestions.rs
    - darkmatter/cli/tests/l1/main.rs
    - darkmatter/dmls/tests/fixtures/response_contracts/a3_completions.json
    - darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json
    - darkmatter/lib/src/blast_radius/symbols.rs
    - darkmatter/lib/src/config/registration.rs
    - darkmatter/lib/src/config/registration/selection.rs
    - darkmatter/lib/src/markdown/compose/expression/data/runtime.rs
    - darkmatter/lib/src/markdown/compose/expression/error.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/blast_radius_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/functions/mod.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate.rs
    - darkmatter/lib/src/markdown/compose/expression/read_gate_tests.rs
    - darkmatter/lib/src/markdown/compose/expression/resolve_ctx.rs
    - darkmatter/lib/src/markdown/compose/passive.rs
    - darkmatter/lib/src/markdown/compose/report_diagnostics/document_events.rs
    - darkmatter/lib/src/markdown/output/command/data.rs
    - darkmatter/lib/src/markdown/schemas/mod.rs
    - darkmatter/lib/src/markdown/schemas/preparation_memo.rs
    - darkmatter/lib/src/markdown/schemas/slots/cache.rs
    - darkmatter/lib/src/markdown/schemas/slots/evaluator.rs
    - darkmatter/lib/src/markdown/schemas/slots/grants/gate.rs
    - darkmatter/lib/src/markdown/schemas/slots/mod.rs
    - darkmatter/lib/src/markdown/schemas/slots/scope_tests.rs
    - darkmatter/lib/src/markdown/schemas/slots/session.rs
    - darkmatter/lib/src/user_events/document_schema.rs
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-darkmatter-schema-body.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/darkmatter-schemas-partials-fm.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
    - darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
    - darkmatter/lib/tests/fixtures/registration_baseline/document_baseline.json
    - darkmatter/lib/tests/fixtures/registration_baseline/fm.json
    - darkmatter/lib/tests/l1/additive_triggers.rs
    - darkmatter/lib/tests/l1/blast_radius_functions.rs
    - darkmatter/lib/tests/l1/function_binding_registry.rs
    - darkmatter/lib/tests/l1/glob_implementation_guard.rs
    - darkmatter/lib/tests/l1/host_template_bundle_scope.rs
    - darkmatter/lib/tests/l1/lifecycle_schema_generation.rs
    - darkmatter/lib/tests/l1/shipped_schema_corpus.rs
    - darkmatter/lib/tests/l1/user_event_schema_producers.rs
    - darkmatter/registration/partials/functions.yaml
    - darkmatter/registration/partials/lifecycle.yaml
    - darkmatter/registration/partials/md-lifecycle.yaml
    - darkmatter/user-events/blast-radius/invalid-symbol-query/event.md
    - darkmatter/user-events/blast-radius/symbol-index-unavailable/event.md
    - darkmatter/user-events/integration/malformed/event.md
    - darkmatter/user-events/schema/malformed/event.md
    - simplified-schema/lib/generated/shipped.json
    - simplified-schema/lib/src/errors.rs
    - simplified-schema/lib/src/lib.rs
    - simplified-schema/lib/src/member_envelope.rs
    - simplified-schema/lib/src/resolve/bundle.rs
    - simplified-schema/lib/src/slots.rs
    - simplified-schema/lib/src/slots/pending.rs
    - simplified-schema/lib/src/slots/reads.rs
    - simplified-schema/lib/src/slots/substitute.rs
    - simplified-schema/lib/src/triggers/assemble.rs
    - simplified-schema/lib/src/triggers/envelope.rs
    - simplified-schema/lib/src/triggers/mod.rs
    - simplified-schema/lib/tests/l1/dynamic_slots.rs
    - simplified-schema/lib/tests/l1/main.rs
    - simplified-schema/lib/tests/l1/registration_mode.rs
    - simplified-schema/schemas/schema-trigger.yaml
    - tree-hugger/lib/tests/l1/symbols_cache.rs
    - claudine/cli/src/args.rs
    - claudine/cli/src/main.rs
    - claudine/cli/src/telemetry.rs
    - claudine/cli/src/commands/help.rs
    - claudine/cli/src/commands/blast_radius/render.rs
    - claudine/cli/src/completion/root_menu.rs
    - claudine/cli/src/completion/engine/tests.rs
    - claudine/cli/tests/l1/main.rs
    - claudine/cli/tests/l1/blast_radius_command.rs
    - claudine/cli/tests/l1/completion_cli.rs
    - claudine/cli/tests/l1/error_guards/transport-allow.toml
    - claudine/cli/tests/l1/snapshots/l1__wrap_basics__help_lists_wrapper_subcommands.snap
    - claudine/cli/tests/l1/snapshots/l1__blast_radius_command__the_redirected_human_report_with_a_finding_and_a_limited_search.snap
    - claudine/cli/tests/level2/main.rs
    - claudine/cli/tests/level2/level2_blast_radius_capture.rs
    - darkmatter/lib/src/markdown/compose/expression/editor_reads.rs
    - darkmatter/dmls/src/lib.rs
    - darkmatter/dmls/src/router.rs
    - darkmatter/dmls/src/slot_jobs.rs
    - darkmatter/dmls/src/symbol_jobs.rs
    - darkmatter/dmls/src/overlay/mod.rs
    - darkmatter/dmls/tests/common/mod.rs
    - darkmatter/dmls/tests/l1/main.rs
    - darkmatter/dmls/tests/l1/symbol_suggestions.rs
    - darkmatter/cli/tests/l1/claudine_schema_bundle.rs
documentation:
    - .claude/skills/os/build-hosts.md
    - tree-hugger/README.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/symbol-reports/streaming-and-failures.md
    - darkmatter/README.md
    - darkmatter/docs/dependencies.md
    - docs/dependencies.md
    - tree-hugger/docs/grammar-tiers.md
    - darkmatter/docs/topics/blast-radius-report.md
    - sniff/docs/sniff-library-architecture.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cache-design/entry-format.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/symbol-records/file-index.md
    - tree-hugger/docs/input-reads.md
    - tree-hugger/docs/repository-facts.md
    - darkmatter/docs/errors/user-events.md
    - docs/testing-strategy.md
    - claudine/docs/topics/schemas.md
    - darkmatter/docs/topics/darkmatter-expressions.md
    - darkmatter/docs/topics/host-registration.md
    - darkmatter/docs/topics/schemas/definition.md
    - darkmatter/docs/topics/schemas/schema-slots.md
    - darkmatter/docs/topics/schemas/schema-triggers.md
    - simplified-schema/docs/topics/language-core.md
    - simplified-schema/docs/topics/language/slots.md
    - simplified-schema/docs/topics/selecting-schema-files.md
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/darkmatter/SKILL.md
    - .claude/skills/tree-hugger/analysis-pipeline.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cache.md
    - .claude/skills/darkmatter/user-events.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/darkmatter/schema.md
    - .claude/skills/simplified-schema/schema-documents.md
    - darkmatter/docs/use-skills/use-darkmatter/authoring.md
    - .claude/skills/darkmatter/dmls.md
    - claudine/README.md
    - claudine/docs/cli/index.md
    - claudine/docs/topics/composition.md
    - tree-hugger/docs/cli.md
    - prompts/_test-scope.md
    - claudine/docs/topics/blast-radius.md
    - .claude/skills/claudine/cli-commands.md
    - claudine/docs/use-skills/use-claudine/SKILL.md
    - claudine/docs/use-skills/use-claudine/cli.md
    - darkmatter/docs/use-skills/use-dmls/features.md
    - darkmatter/docs/use-skills/use-dmls/schemas.md
completed-phase: 6
implemented: true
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

## Phase 4

### Wave 4 — run as two parallel subagents

**Bind report functions** (Darkmatter functions, Tree Hugger cache entry point).

- `blast_radius(params?)`, `get_symbols(query)`, `find_symbol(query)` and `get_public_symbols()` are registered in `darkmatter/registration/partials/functions.yaml` (new "Blast Radius" category, named types `blast-radius-report` and `symbol-record`; the plan's `darkmatter/schemas/partials/` path does not exist) with runtime handlers in `functions/blast_radius.rs`.
- `blast_radius()` is `SlotClass::Rejected`; dry-run, validation and editor evaluation defer it with the new `DeferralReason::RepositoryComparison`, so no passive request reaches Git (L1: a dry run in a directory with no checkout defers, while the real run fails `no-checkout`).
- The symbol functions query a new Darkmatter adapter, `darkmatter/lib/src/blast_radius/symbols.rs` (`SymbolIndex`, `AnalysisPolicy::{AnalyzeMissing, StoredOnly}`), over Tree Hugger per-file extraction and `SymbolCache`. Tree Hugger gained `SymbolCache::configured_from(…)` (captured environment and home) and `query_stored(…)` (answers from stored rows only, never analyzes). Memoization is request-local (`SymbolMemo` on `DataRuntime`) and re-authorizes each use.
- Read policy: `InProcessProvider` gained `with_observer`/`with_cache`; the expression path wires the request's read gate through it.
- New events `blast-radius/invalid-symbol-query` and `blast-radius/symbol-index-unavailable` are registered (templates, classification table, producer contracts, docs). Failed calls carry `ExpressionError::BlastRadius { code, detail, … }`, so `err.code` reads `blast-radius/*`.
- Generated: `just user-event-catalog --write`, the `err` registration baseline (blessed), `just regen-expr-doc`, and DMLS's `a3_completions.json` golden (adds only the four labels).

**Layer additive triggers** (SimplifiedSchema, Darkmatter registration, Claudine member).

- `registration-mode: additive` on the `schema-trigger` envelope. Omitted means identifying; null, wrong type, empty and unknown values are refused at a located field. Additive members need an open, non-empty payload with no closure, required keys, defaults or generated values.
- `Selected` carries `additive: Vec<AdditiveMember>`; the layer sits below host typing, schema-root triggers and document/inline schemas. Shadowed slots are skipped.
- `claudine/registration/blast-radius.yaml` ships the member (`unknown(required)` match plus a `none` child for null).
- `dynamic_list`: an empty resolved suggestion list leaves an ordinary string. Deduplication keeps first-seen order using a set of keys (linear time).
- Docs: `host-registration.md`, `schemas/{schema-triggers,definition,schema-slots}.md`, `claudine/docs/topics/schemas.md` (command and editor parts marked **planned**), SimplifiedSchema `language-core.md` and `language/slots.md`.
- `simplified-schema/` has no `_test_local_all`-based `just test`, so `just test-slice` refuses there; the subagent narrowed with `BISCUIT_TEST_NARROW='<filter>' just _test simplified-schema --features work-counters,terminal` (same build).
- Open issue handed to "Bind document scope": the member's payload is a slot template, so a matching document checked with no slot session fails with `UnresolvedSlots`.

### Schema execution checkpoint

**Regenerate shipped schemas.** Ran `just user-event-catalog --write` (darkmatter/), root `just shipped-schemas`, then `just user-event-catalog --check` (177 templates, 191 classifications) after both Wave 4 tasks. The full test run later needed three more generated or hand-kept artifacts, which were then rerun:

- `just regen-lifecycle-schema` (darkmatter/): the four new catalog functions are now lifecycle verbs, and `blast_radius` and `get_public_symbols` are zero-argument bare verbs.
- The hand-kept verb lists in `claudine/registration/{action,lifecycle-events}.yaml` and `darkmatter/registration/partials/md-lifecycle.yaml` (verb patterns, `bare-verb`, `md-bare-verb`).
- Root `just shipped-schemas` again.

Each area's `just shipped-schemas --check` passes (simplified-schema, darkmatter, claudine).

**Bind document scope** (subagent).

- `SlotSession` derives the validated document's scope (checkout, package, area), passes it through `SlotEvaluator`, and sets it on `ResolutionContext`. `DocumentScope::of` prefers it over the schema file's own context.
- `slots/cache.rs::resolution_key` includes the scope.
- The memo's read authority is now `ReadGate::authority()` (the run's grants id, an approval counter, and the reading context) instead of the gate's pointer, so all slots in one command share one index per scope.
- `UnresolvedSlots` fix: `DarkmatterSchemas::additive_layer` degrades an additive payload whose slots only feed `suggest(...)` to a plain string when it cannot be resolved (no session, passive, pins-only, or unapproved read). The new SimplifiedSchema helpers are `slots::advises_only` and `PendingSchema::without_suggestions()`.
- Tests: `slots/scope_tests.rs` (one fixture with sibling packages, an area doc, an unowned doc, an unavailable index, and a denied read; the schema lives in another package), `claudine/lib/tests/l1/additive_registration.rs::a_blast_radius_prompt_passes_the_embedded_launch_checks_without_a_slot_session`, `darkmatter/cli/tests/l1/compose_additive_suggestions.rs::a_blast_radius_only_document_composes`, and `additive_triggers::an_unresolved_additive_suggestion_is_an_ordinary_string`.
- With the degrade switched off, the Claudine test and the sessionless Darkmatter test fail.
- The subagent ran one `cargo check -p darkmatter --tests` against the slice-only rule; nothing depends on it.

### Gates, first pass, and fixes

- `just lint`: clean in simplified-schema, tree-hugger, darkmatter, and claudine.
- `just test --no-fail-fast`:
  - simplified-schema: 2408/2408.
  - tree-hugger: 7462 passed, none slow.
  - darkmatter: 13 failures in four groups.
  - claudine: 62 failures. This run overlapped subagent slices and rebuilds; many failures took 0.002 s (a test binary rebuilt underneath the run), and 2,011 tests were slow from load.
- Darkmatter groups and fixes:
  1. Function-inventory guards did not list the new functions. Updated `functions/mod.rs` (input-reading count 28→31; the symbol functions are `Listing` reads), `read_gate_tests.rs` (call table; `SILENT_LISTING_REFUSAL` exempts the symbol functions from the "a refusal is typed" check, because a refused listing entry is left out rather than failing the call — the slot scope tests prove it), and `tests/l1/function_binding_registry.rs` (scan list plus four binding rows).
  2. The lifecycle verb projection needed regeneration (count 132→136 in `lifecycle_schema_generation.rs`), plus the md and Claudine hand-kept verb lists above.
  3. `shipped_schema_corpus`: `blast-radius.yaml` is classified `Trigger`; `functions.yaml` is listed as a `null` user (`blast-radius-report.base.commit`). The inline `$schema` check now accepts an unknown named type only when the trigger's own `types` declares it (`declares_local_type`); `blast-radius.yaml` is the first shipped trigger with `types:`.
  4. An embedded template boundary regression, fixed by a subagent. Making embedded template payloads resolvable sent a listed sibling's virtual `<bundle>/…` path to the host read gate ("needs approval"). Now `simplified-schema/lib/src/slots/reads.rs` admits listed members of an embedded bundle without asking the host, `resolve/bundle.rs::is_virtual_member` names them, and `grants/gate.rs::is_schema_file` never probes a virtual path on disk. `an_embedded_template_keeps_its_embedded_boundary` was replaced by `an_embedded_template_resolves_a_listed_member_from_its_verified_bytes` and `an_embedded_template_refuses_an_unlisted_sibling`. A slot's own relative read in an embedded trigger still fails in `biscuit-file` (`RelativeContextDirectory`), so no read relative to the working directory is possible.
- Claudine fixes:
  - `claudine_schemas` verb parity: the hand-kept lists above.
  - `context_expressions_function_order_snapshot`: accepted; it adds only the "Blast Radius" category with its four functions.
  - Three `scaling_tests::counted` parse-count tests saw a constant +2. The work counters are global to the process and nextest runs each test in its own process, so the first preflight also paid the one-time load of the memoized Claudine host profile, which parses the `blast-radius.yaml` slot expression. `counted::work()` now loads `claudine_hosts()` before taking its snapshots; the formulas are unchanged. A probe showed two later 10-step preflights cost exactly 600 each.

### Gates, final pass (Linux, build-linux)

| Area | Result | Slow (≥ 5 s) |
| --- | --- | --- |
| simplified-schema | 2408/2408 | 0 |
| tree-hugger | 7462/7462 (first pass; not touched after) | 0 |
| darkmatter | 21845/21852, then 7 golden/baseline cells blessed (below); all pass | 37, unchanged from the first pass |
| claudine | 18295/18295 | 1082 (claudine-cli 1059, claudine 23) |

- After the darkmatter rerun, seven failures were all goldens that now carry the new verbs. They were blessed:
  - `DARKMATTER_BLESS_RECURSIVE_GOLDEN=1`: six files under `recursive_schema_golden/golden/`.
  - `DARKMATTER_BLESS_REGISTRATION_BASELINE=1`: `document_baseline.json` and `fm.json`.
  - DMLS `shared_type_editor/claudine_lifecycle.json`, rewritten from the observed output; the diff only adds the new verbs.
  - The 50 affected tests pass.
- `just lint` is clean in all four areas, run again after the last edits. `just check-tier-coverage` strands nothing in any of them. Root `just shipped-schemas` reports every artifact current; each area's `just shipped-schemas --check` and `just user-event-catalog --check` pass.
- Slow tests: none is a test added or changed in this phase. Darkmatter's 37 are DMLS editor tests (`claudine_editor_parity`, `claudine_schema_discovery`, `claudine_task_guards`, `registered_error_codes::container_events::reads::*`, …) and the count is the same in both runs. Claudine's are spawn-heavy claudine-cli tests; this host's recorded history shows 540–1,004 slow claudine-cli tests per run before this phase (`~/.rusty-biscuit/test-timings/…/slow-tests.jsonl`). No speed-up attempt was made, because they are pre-existing, share a host-wide cause outside this phase's code, and their count is in the historical range.

### Test scope brackets

- **Bracket 1:** each subagent ran slices scoped to the modules it changed (listed in its report above); `hug blast-radius` was not used. The phase moved straight to bracket 2, because the changes touch registration, slot and function-registry plumbing that many tests reach through shipped artifacts and generated goldens, which no symbol search sees.
- **Bracket 2:** full `just test --no-fail-fast` in simplified-schema, tree-hugger, darkmatter (including darkmatter-cli and darkmatter-lsp) and claudine; see the two passes above.
- **Bracket 3:** run, because the shared interface changed: `RegisteredTrigger::identifying` is now an `Option`, and there are new public variants, functions and catalog entries. The packages outside those areas that depend on simplified-schema, darkmatter or tree-hugger are biscuit-icon-cli, biscuit-speaks-cli, biscuit-terminal-cli, messenger, messenger-cli, playa-cli, research and sniff-detection-cli. A search of their sources finds no use of any changed symbol, so no test of theirs exercises the change; `cargo check --tests` over all eight compiles cleanly.

### Cross-OS check

Needed, because this phase changes file-system access and path handling: the symbol index lists and reads checkout files, the cache path now resolves from a captured environment, and virtual embedded-bundle paths are kept off the disk. Each run is `just cross-check <package> --os <os>`, with the OSes running at the same time. Run tables are in the next section.

- **Rig disk:**
  - build-wsl was full (7.8 MB free) and bolt nearly full (6.5 GB).
  - `just sweep-status` found nothing to reclaim on WSL, and `scripts/cross-check-refresh.sh --dry-run` found nothing safe to remove: the other clones hold uncommitted or unpushed work.
  - I removed only the incremental compilation caches in this worktree's own cross-check clones (about 24 GB on WSL, 61 GB on macOS).
  - WSL still ran out of disk while building darkmatter-cli. I removed the incremental cache that build created, leaving 10 GB free.
- **Windows round 1:** one failure, `host_template_bundle_scope::an_embedded_template_refuses_an_unlisted_sibling`. The refusal was correct, but the message shows the virtual member path with the host's separators (`<acme>\schemas\stray.yaml`), as an installed member's path is shown. The assertion now checks `stray.yaml`, ``in bundle `acme` `` and "no listed member", like the installed-bundle test. It passes on Linux.

#### Cross-OS results

Tests run / failed per package (L1, full package):

| Package | Windows (build-win) | macOS (bolt) | WSL2 (build-wsl) |
| --- | --- | --- | --- |
| simplified-schema | 2896 / 0 | 2897 / 0 | 2897 / 0 |
| tree-hugger | 4465 / 0 | 4470 / 0 | 4471 / 0 |
| darkmatter | 15510 / 1, fixed; `host_template_bundle_scope` 7/7 on rerun | 15601 / 0 | 15600 / 0 |
| darkmatter-cli | 3463 / 0 | 3490 / 0 | not run: disk full during build |
| darkmatter-lsp | 2735 / 0 | 2742 / 0 | not run: disk full during build |
| claudine | 8300 / 0 | 8399 / 0 | not run: disk full during build |
| claudine-cli | 8132 / 0 | 9574 / 0 | not run: disk full during build |

Windows and macOS are proven for every changed package. WSL2 is proven for simplified-schema, tree-hugger and darkmatter; darkmatter-cli, darkmatter-lsp, claudine and claudine-cli could not build there for lack of disk. Nothing failed on WSL, so `os-failing` is not set. Slow-test counts on the rigs were not collected.

### Phase 4 status

Implementation complete. All Phase 4 tasks are checked off in the plan.

## Phase 5

- 2026-12-17: started. Work split by package so no two subagents edit the same file:
  the `claudine blast-radius` command and `select-tests` (claudine-cli), and the DMLS
  editor refresh (darkmatter lib symbol-function policy + dmls). The surface parity
  checkpoint follows once both land.

### Expose report command

- `claudine blast-radius [--base <BASE>] [--depth <N>] [--document-root <DIR>]... [--no-documents] [--json]`

  Correction, 2026-12-18: the earlier synopsis retained `--root`; the current CLI and the spec use `--document-root`, verified by the root-option CLI tests.
  and `claudine blast-radius select-tests` (same report flags) in
  `claudine/cli/src/commands/blast_radius/{mod,render}.rs`. Dispatched in `main.rs` right after
  `Doctor`, before the Darkmatter configuration load and first-run setup; `args.rs`, `telemetry.rs`,
  `commands/help.rs` (new "Change Analysis" group) and `completion/root_menu.rs` list it.
- The provider is `InProcessProvider::configured_from(&RequestSnapshot)` (new, Darkmatter library):
  `TREE_HUGGER_DB` from the captured environment relative to the launch directory, else the
  captured home's `.tree-hugger.db`; no `std::env` read, so the context-construction guards stay
  green. Reads use the admit-all observer: Claudine has no read gate outside schema slots, which
  matches an ordinary composition's `blast_radius()`.
- Exits: 0 for a report or slice plan (findings and partial coverage included); 1 for a
  `BlastRadiusError` (template message and code on stderr, nothing on stdout) or a stdout write
  failure; 2 for clap usage errors and for an unusable `BISCUIT_SLICE_MAX_TESTS`, which is checked
  before the report and before any `just` starts.
- Human output: base and commit, changed packages, coverage (only skipped/limited rows, else
  "Every stage searched its whole scope."), brackets 1–3, documents, findings. A runnable filter is
  one code span beside its launch directory, never shell-quoted. Redirected stdout is plain and
  unwrapped so a filter is never split. `--json` and `select-tests` write one pretty JSON document.
- `select-tests` runs the Phase 3 `slices::select` with `JustRunner` over the in-memory report; it
  lists (`just test-slice … --list-json`) and runs no test. The Phase 3 dead-code allowances on
  `slices`, `JustRunner` and `RunnerError` are gone; `execute`, `SliceRunner::run`, `RunOutcome`,
  `SliceRun`, `PendingCase`, `Execution` and `STALE_EXIT` keep narrow `not(test)` allowances because
  no command runs slices (the prompt workflow runs `just test-slice` itself).
- Parity work found the human report double-escaping template-prepared finding messages
  (`\`path\``); `render::message_markup` now uses a prepared message as is. I then made a finding's
  document path repository-relative in the human report (it printed the absolute file identity);
  the root is canonicalized with `canonicalize_simplified` because the diagnostic names its file by
  identity.
- A real run of `claudine blast-radius --base head --no-documents` on this monorepo (debug build,
  large uncommitted tree) did not finish within 5 minutes. That is report speed, measured by Phase 6
  ("Measure report path"), not this wiring.

### Refresh editor suggestions

- Library: `SymbolReading { policy, generation }` on `ResolutionContext::symbol_reading` (default
  analyze-missing). Editor observations are forced to stored-only; DMLS slot jobs set it through
  `SlotSession::with_symbol_reading`. The reading is part of `resolution_key` and the symbol memo
  key. `admit_call` admits `get_symbols`, `find_symbol`, `get_public_symbols`; `blast_radius()` stays
  refused. A cold stored-only query is an ordinary `[]`/`null`, and the unstored files queue a
  `SymbolRefresh` (`DataRuntime::take_symbol_refreshes`); `SymbolRefresh::run(&cancel)` analyzes and
  stores through the same read gate.
- DMLS: `darkmatter/dmls/src/symbol_jobs.rs` coalesces refreshes per checkout, scope and database on
  a `dmls-symbols` worker, never on a request. `SlotSnapshots::publish_symbols` bumps the generation,
  stales only documents whose slots listed that scope, and re-demands them. A changed inventory
  publishes even when no analysis is new; a verified unchanged scope does not loop.
  Correction, 2026-12-18: the analyzed-only condition was removed by the repair, verified by
  the deletion-with-zero-analysis and DMLS refresh-state tests. `SchemaLayers::withheld`
  demands a slot job for the additive member that editor assembly degrades to a plain string
  (proved load-bearing by disabling it).
- Found and fixed: a slot defined in a file outside the checkout (an installed host's member under
  `~`) evaluated in an invalid context, so every read was refused regardless of
  `permissions.file-read`. `slots/evaluator.rs::slot_context` now falls back to the trusted-external
  context composition already uses for such files (see decisions-for-review).
- Docs: `darkmatter/docs/topics/schemas/schema-slots.md` (symbol suggestions in the editor, with a
  sequence diagram and state table), one line in `darkmatter/docs/topics/blast-radius-report.md`;
  skills `.claude/skills/darkmatter/SKILL.md` and `dmls.md`.

### Verify surface parity

- `blast_radius_command::parity::{empty_change, removed_export, known_fixture_read,
  incomplete_coverage}`: `claudine blast-radius --json --base head` against an in-process effectful
  composition of `blast_radius({base:'head', …})` over the same fixture and `TREE_HUGGER_DB`; parsed
  JSON is identical in all four states, and each asserts its distinguishing fact. No mismatch.
- Frozen human output: `blast_radius_command::the_redirected_human_report_with_a_finding_and_a_limited_search`
  (insta; `blast-radius/missing-symbol` from `docs/kit.md`, a `depth_truncated` limited search).
- Styled view: `level2_blast_radius_capture::level2_blast_radius_report_is_styled_in_tmux` (shared
  tmux pane, no focus change; `#[cfg(unix)]` like its neighbors).
- Registration and host ownership:
  `additive_registration::a_blast_radius_only_document_passes_the_embedded_checks_and_keeps_its_host`
  (Claudine embedded path), and `claudine_schema_bundle::md_compose_keeps_a_blast_radius_only_document_md_s_own`
  / `md_compose_keeps_a_claudine_prompt_with_a_blast_radius_entry_claudine_s` (`md compose` with the
  installed Claudine registration, `include_str!` of each member).

### Gates and test scope (Linux, build-linux)

- Bracket 1/2: the subagents' slices (all green, every new test ≤0.3 s), then the full area runs.
  `darkmatter/` `just test --no-fail-fast`: 21,864 run, 0 failed (darkmatter 15,603; darkmatter-cli
  3,486; darkmatter-lsp 2,748; zed-dmls-cli 27). `claudine/` `just test --no-fail-fast`: 18,321
  run, 0 failed. After my last edit (repository-relative finding paths in `render.rs`):
  `just test-slice 'test(/^blast_radius_command::/) | test(/^commands::blast_radius::/)'`: 58 passed.
  L2: `just test-l2 level2_blast_radius_capture::` passed (0.27 s).
- `just lint` passes in `darkmatter/` and `claudine/`. `just check-tier-coverage` for `claudine`
  and `darkmatter`: nothing stranded.
- Bracket 3: the seam changes are additions to Darkmatter's API (`InProcessProvider::configured_from`,
  symbol-reading and refresh types); nothing exported was removed or retyped. The dependents
  outside the two areas (research, messenger, messenger-cli, sniff-cli, playa-cli,
  biscuit-icon-cli, biscuit-terminal-cli, biscuit-speaks-cli) were compile-checked with their test
  targets (`cargo check --tests -p …`): clean. No dependent test reads changed output.
- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py`): `packages` = claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, simplified-schema, tree-hugger, test-toolkit (`change_class: package`; the last
  three come from Phase 4's uncommitted edits), so the gates ran.
- Slow tests (pre-existing, not caused by this phase; no fix attempted beyond measurement, because
  each group's cause is outside this phase's code):
  - darkmatter-lsp: 41 tests ≥5 s in the package run (`claudine_schema_discovery::*`,
    `claudine_task_guards::*`, `edit_action_editor::claudine_*`, `lifecycle_host_profile::resume_pacing::*`,
    `registered_error_codes::container_events::reads::*`), 5.0–7.9 s. Measured alone:
    `claudine_task_guards::task_guards_root_literal` 5.2 s (6.6 s in run),
    `registered_error_codes::container_events::reads::inline_sequence` 5.8 s (7.9 s in run): slow
    alone, so intrinsic (one DMLS session start with the Claudine bundle per test). The same set
    was slow (37–38 tests) on every recorded run at the Phase 3 commit and earlier.
  - claudine-cli: 1,070 tests ≥5 s and claudine 22, in a run where the host's load average was
    18–20 from outside work. Earlier runs record 987–1,059 slow claudine-cli tests, so this is the
    standing baseline of spawn-heavy dry-run tests under load, not this phase.

### Cross-OS check

Required: this phase changes path handling (explicit relative `--document-root`, repository-relative finding
paths, the slot context for slots defined outside the checkout) and wires process spawning
(`select-tests` → `just`). `just cross-check <pkg> --os <os>`, every package in full:

| Package | Windows (build-win) | macOS (bolt) |
| --- | --- | --- |
| darkmatter | 15,513 passed | 15,604 passed |
| darkmatter-lsp | 2,742 passed | 2,749 passed |
| darkmatter-cli | 3,465 passed | 3,492 passed |
| claudine | 8,301 passed | 8,400 passed |
| claudine-cli | 8,157 passed | 9,599 passed |

No failures on either OS. Slow counts on the rigs were not collected.
WSL2 (build-wsl): not run. Both attempts ended `BUSY` (exit 75) after the 30-minute wait: the WSL
leg uses a lock on `build-win:/home/ken/coding/build-linux--feat-fix-sequence/.cross-check.lock`.
The first attempt overlapped the Windows leg. The second ran after Windows had finished and still
found the lock held, with an empty `owner`. Per the `os` skill, a lock is removed only by its
owner, so I left it. Nothing failed on WSL, so `os-failing` is not set. The final phase must clear
that lock (and the disk space noted in Phase 4) before its WSL check.

### Phase 5 status

Implementation complete. All Phase 5 tasks are checked off in the plan.

## Phase 6

### Documentation (Wave 6, "Document supported workflow")

- New canonical page `claudine/docs/topics/blast-radius.md`: options, the
  human report (a real sample from the measurement fixture), "What needs a
  person" (manual review items), `select-tests` and the slice plan (a real
  plan from the same fixture), exit status and registered errors, a declared
  `blast-radius` list, and a composed `blast_radius()` with an `err.code`
  failure handler. It links to Darkmatter's report page for the data shape
  rather than restating it.
- Updated: `claudine/README.md` (Change Analysis section),
  `claudine/docs/cli/index.md` (Change Analysis help group and paragraph),
  `claudine/docs/topics/schemas.md` (removed two stale **planned** markers:
  the command and editor suggestions now exist; the schema row was already
  present), `claudine/docs/topics/composition.md` (the planned inline
  `blast_radius` key is disambiguated from the `blast-radius` list).
- Drift found and fixed in `darkmatter/docs/topics/blast-radius-report.md`:
  it still said `claudine blast-radius --json` and the caller's read policy
  were **planned**. Both exist (`InProcessProvider::with_observer`, passed by
  the `blast_radius()` expression). Code taken as correct; doc corrected.
- Drift fixed in `tree-hugger/docs/blast-radius.md` ("**Planned:** the
  repository report carries cross-package dependents"); it now points to the
  repository report. `tree-hugger/docs/cli.md` gained the link to
  `claudine blast-radius` with grammar tiers and scope coverage.
- `darkmatter-expressions.md`, `host-registration.md`, and
  `schemas/schema-slots.md` already carried the callable signatures, the
  additive registration rules, and the document-bound slot behavior from
  Phases 4–5; checked, nothing to change.
- `docs/testing-strategy.md`: `--list-json` now names
  `claudine blast-radius select-tests`. The slice recipe section was already
  complete.
- `prompts/_test-scope.md`: bracket 1 now runs
  `claudine blast-radius select-tests` (fresh selection after edits, one
  global budget with overflow covered by bracket 2, absent/unavailable
  selectors are not passes), with `hug blast-radius` as the fallback;
  bracket 2 names focused `changed_input` runs. The manual bracket 3 seam
  guard and the OS guidance are unchanged.
- Dependency tables: no crate was added or removed in Phases 5–6 (the only
  edges, darkmatter → tree-hugger `core` and the tree-hugger tier features,
  were documented in Phase 1). Nothing to change.
- Repo skills: `.claude/skills/claudine/{SKILL,cli-commands}.md` (command
  row, topic link), `.claude/skills/tree-hugger/SKILL.md` (measured cost of
  repository facts).
- Caller skills: `use-claudine` (`SKILL.md`, `cli.md`), `use-darkmatter`
  (`authoring.md`), `use-dmls` (`features.md`, `schemas.md`). Published with
  `just publish-skills` from `claudine/` and `darkmatter/`. Checked the
  published text: inline `{{{ … }}}` publishes as `{{ … }}`; the fenced
  example in `authoring.md` was first written with triple braces, which a
  fence keeps verbatim, and was corrected to double braces and republished.

Code change found while writing the docs: the human report printed
"file read, file read" for a test reached only by a file read (distance
`null`, proof `file_read`). `render.rs::candidate_line` now prints the proof
alone when there is no distance. Test:
`commands::blast_radius::render::tests::a_test_reached_only_by_a_file_read_names_its_proof_once`
(fails on the old code: it asserts the line text and the absence of the
doubled phrase).

### Measurement (Wave 6, "Measure report path")

Host: this Linux build host (16 cores), release builds of `claudine` and
`md` from this tree (`cargo build --release -p claudine-cli` /
`-p darkmatter-cli`). Historical comparison point: `ae1fd0fea`, as measured
in the spec; no new baseline was taken there.

**Hermetic fixture** (`/tmp/br-measure/make-fixture.sh`, recorded here as
the method): a Cargo workspace of three packages in three areas (`sig`,
`app` depending on `sig`, `other`), each area with a `justfile` whose `test`
recipe calls `_test_all` and whose `test-slice` recipe only runs
`cargo nextest list --message-format json`. Committed on `main`; the
uncommitted change is a signature change of `sig::api`, a body edit in
`other`, an edited `app` integration test, and an edited fixture an `app`
test reads with `include_str!`. `docs/sig.md` holds a `blast-radius` list
with one unqualified name and one missing `path#Name`. Base `head`.
Temporary cache `TREE_HUGGER_DB=/tmp/br-measure/th.db`.

| Sample | Time |
| --- | --- |
| report `--json`, cold cache | 93 ms |
| report `--json`, warm (3 runs) | 52 / 57 / 55 ms |
| warm, `--no-documents` | 27 ms |
| warm, `--depth 1` | 51 ms |
| warm, human view | 53 ms |
| uncached (no locatable database) | 64 ms |
| `select-tests`, warm (includes three `just test-slice --list-json` listings of an already built workspace) | 229 ms |

Report size: 20,732 bytes of JSON; cache 124 KB. Stage work: 3 changed
packages, bracket 1 with 5 candidates, bracket 2 with 3 full runs, bracket 3
with 1 consumer skipped as `covered_by_full_run`, 1 document, 2 findings.
The slice plan selected 5 of 5 reached cases in 3 launch directories
(overflow 0, no absent or unavailable selector). The `test-slice` recipe of
the fixture can only list, and the plan's JSON names only listing commands
on stderr, so the list-only path started no test.

Cold and warm reports are equal except for the findings' `at` timestamps:
each finding is a Darkmatter diagnostic record, which stamps its creation
time. Documented in the Claudine page; see decisions-for-review.

**Warm indexed suggestion sample** (same fixture, temporary cache
`/tmp/br-measure/sym.db`, `md compose` of a document in `sig/lib/` calling
`get_public_symbols()` and `find_symbol("api")`): cold 78 ms, warm 49 / 50 /
46 ms; answer `["api","helper"]` and `sig/lib/src/lib.rs`.

**Real-monorepo samples (beyond rule 14, to answer Phase 5's open
question).** This worktree, two changed files, `--base head`, the user's
warm `~/.tree-hugger.db`, release build:

| Sample | Time |
| --- | --- |
| `--no-documents --json` (first) | 19.4 s |
| `--no-documents --json` (repeat) | 17.8 s |
| `--no-documents --depth 1` | 17.7 s |
| with documents | 18.6 s |
| `md compose` baseline, no call (darkmatter/lib) | 133 ms |
| `get_public_symbols()` in `darkmatter/lib` (3,723 names), warm | 2.4–2.6 s |
| `get_symbols("*Event")` in `darkmatter/lib`, warm | 1.3 s |

Where the report's time goes (16 gdb stack samples of the main thread, one
per second, process run under gdb because `ptrace_scope` forbids attaching):
about 3 samples in `darkmatter::blast_radius::documents::walk`, called from
`repository_facts`' transclusion lookup, which walks the document roots for
`::file` chains even with `--no-documents`; about 7 in
`tree_hugger::package::references::input_reads::package_input_reads`, which
for each of the 78 Cargo packages reads every Rust file's stored analysis
and builds its Rust placements (`resolver::build`) before any read is
matched against the changed paths; and about 4 in the reference and
cross-package search (`evidence::walk`, `World::build`). Depth does not
matter. The Phase 5 report of more than 5 minutes was a debug build over a
large dirty tree; a release build over a small change finishes in about
18 s.

Correction, 2026-12-18: the 1.3–2.6 s figures above measured the pre-repair
adapter, which enumerated and read package files for a warm symbol lookup.
They are historical measurements, not timings of the repaired scope index.
The current stored-only path reads published inventories without source walks,
reads, or analysis; command advisory queries reuse a recent publication, while
current-declaration queries refresh it. Verified by the expression publication
work-counter tests and the DMLS warm-completion test in this review. No new
large-repository timing is inferred from those tests.

### Release checkpoint ("Verify release scope"), Linux

Requirement-to-test mapping for this phase's one behavior change (the human
report's line for a file-read candidate): the new unit test
`commands::blast_radius::render::tests::a_test_reached_only_by_a_file_read_names_its_proof_once`
(public observable result: the rendered line). No other behavior changed;
everything else in this phase is documentation, so no input-robustness
cells apply to Phase 6 (no parser, loader, or configuration reader changed).

Test scope:

- **Bracket 1** (narrowed): `just test-slice 'test(/^commands::blast_radius::/) | test(/^blast_radius_command::/)'`
  in `claudine/`: 59 passed. That covers the renderer's unit tests, the
  command's CLI tests, and the frozen redirected-report snapshot (it has no
  file-read candidate, so it did not change).
- **Bracket 2**: `just test --no-fail-fast` in `claudine/`: 18,322 passed,
  0 failed, exit 0 (28 m 42 s with the host shared). `just lint` in
  `claudine/`: clean.
- **Bracket 3**: skipped. `affected_scope.py` reports no reverse
  dependencies for `claudine-cli` (a binary). The changed output is the
  human view only; `--json` and the slice plan did not change.
- The scope calculator also named `darkmatter`, `darkmatter-cli`, and
  `test-toolkit` (docs read by tests). Darkmatter's full L1 ran below;
  `test-toolkit::ci_workflow_contracts::active_ci_authority_matches_the_retirement_contract`
  (reads `docs/testing-strategy.md`) passed via `cargo nextest run -p
  test-toolkit -E 'test(=…)'`, because the `tools` area has no sliceable
  `just test-slice`.

Release scope (plan's checkpoint), serially on this host:

| Area | `just test --no-fail-fast` | `just lint` |
| --- | --- | --- |
| `darkmatter` | 21,864 passed, 10 skipped, 52 slow | clean |
| `darkmatter/dmls` | 21,864 passed, 10 skipped, 56 slow (same suite as `darkmatter`) | (with `darkmatter`) |
| `tree-hugger` | 7,462 passed | clean |
| `sniff` | 4,000 passed, 38 skipped | clean |
| `simplified-schema` | 2,897 + 2,408 passed | clean |
| `claudine` | 18,322 passed, 1,079 slow | clean |

- Claudine L2 terminal test:
  `BISCUIT_TEST_LEVEL=2 BISCUIT_TEST_LEVEL_REQUIRED=2 cargo nextest run -p claudine-cli --features terminal-tests,test-fixtures -E 'test(/^level2_blast_radius_capture::/)'`:
  1 passed (tmux backend, never focused). `just test-l2 <filter>` could not
  be used: the recipe interpolates its arguments unquoted twice, so a
  filter containing parentheses is a bash syntax error.
- `just check-test-interrupts` (root): 36 areas pass;
  `tools/evidence-store` (exit 1) and `tools/test-audit` (exit 0) fail.
  Neither area, nor `just/`, is touched by this feature or this phase:
  pre-existing.
- Shipped schemas: `just shipped-schemas --check` in `claudine/` and
  `darkmatter/` pass; `just user-event-catalog --check` in `darkmatter/`
  verifies 177 templates and 191 classifications. No generated file changed.
- CI scheduling and the CI test-input implementation were not touched.

Slow tests (Linux): 1,079 `claudine-cli` L1 tests at or above 5 s, 52–56 in
`darkmatter`. Attempt 1: measured the four slowest alone (`just test-slice`):
`file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file`
13.8 s (16.6 s in the package run),
`dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::matching`
10.3 s (13.5 s), `dry_run_body_mode::admitted_standalone_task_group_registers`
10.2 s (12.4 s), `task_input_precedence::a_task_file_with_decides_without_a_setter`
9.3 s (9.8 s). They are slow alone, so the cost is in the tests or the
code they spawn. The timing history shows the same tests at 13–15 s, and
987–1,070 slow `claudine-cli` tests per run, on `d3cca328d` (before this
feature) and on every phase commit since. Pre-existing and not caused by
this work; no second attempt across ~1,000 tests in code this phase did not
touch.

### Cross-OS check

Applies: across all phases the plan changed path handling, file-system
access, process spawning, and terminal output, and its blast radius is nine
packages. Phase 5 passed `darkmatter`, `darkmatter-lsp`, `darkmatter-cli`,
`claudine`, and `claudine-cli` on Windows and macOS; since then only
`claudine-cli`'s source changed (this phase's `render.rs`), and no test of
the Darkmatter or Claudine library packages reads a file this phase changed
except the Linux-only phrase checks above. So Windows and macOS ran
`claudine-cli` plus the four packages Phase 5 did not run; WSL2, which never
ran for this plan, runs all nine. Legs ran concurrently with
`just cross-check <pkg> --os <os>` per package; Windows and WSL2 share a
machine and ran one after the other.

Before the WSL2 leg: the stale lock Phase 5 reported
(`build-wsl:~/coding/build-linux--feat-fix-sequence/.cross-check.lock`, an
empty `owner` file from 12:36, no cargo or nextest process running) was
removed, with 22 GB of leftover `cross-check-build-linux-*` run folders of
this worktree's clone (`git worktree prune` afterwards). Free space went
from 10 GB to 29 GB.

| OS | Package | Tests run | Failed | Slow (≥ 5 s) |
| --- | --- | --- | --- | --- |
| macOS (bolt) | `claudine-cli` | 9,600 (317 skipped) | 0 | 729 |
| macOS | `tree-hugger` | 4,470 | 0 | 0 |
| macOS | `tree-hugger-cli` | 2,982 (37 skipped) | 0 | 0 |
| macOS | `sniff` | 3,007 (38 skipped) | 0 | 0 |
| macOS | `simplified-schema` | 2,897 | 0 | 0 |
| Windows (build-win) | `claudine-cli` | 8,158 (13 skipped) | 0 | 2,501 |
| Windows | `tree-hugger` | 4,465 | 0 | 0 |
| Windows | `tree-hugger-cli` | 2,971 (37 skipped) | 0 | 0 |
| Windows | `sniff` | 2,891 (32 skipped) | 0 | 0 |
| Windows | `simplified-schema` | 2,896 | 0 | 0 |

The slow `claudine-cli` tests on macOS and Windows are the same
spawn-heavy CLI tests that are slow on Linux. They predate this feature
(see the Linux slow-test note) and were not attempted again per OS.

WSL2 (build-wsl), one package at a time:

| Package | Tests run | Failed | Slow (≥ 5 s) |
| --- | --- | --- | --- |
| `claudine-cli` | 9,601 (315 skipped) | 0 | 2,033 |
| `darkmatter` | 15,603 (66 skipped) | 0 | 0 |
| `darkmatter-cli` | 3,490 (86 skipped) | 0 | 4 |
| `darkmatter-lsp` | 2,748 (9 skipped) | 0 | 120 |
| `tree-hugger` | 4,471 | 0 | 0 |
| `tree-hugger-cli` | 2,991 (37 skipped) | 0 | 0 |
| `sniff` | 2,983 (37 skipped) | 0 | 0 |
| `simplified-schema` | 2,897 | 0 | 0 |
| `claudine` | **not run** | | |

- `claudine` (the library) was started on WSL2 and stopped at test 2,966 of
  8,400 with no failure: the WSL2 leg runs it with 4 threads at about 45
  tests a minute, over 3 hours, longer than a background job may run here.
  It passed on Windows and macOS in Phase 5 and on Linux in this phase, and
  this phase changed none of its source. It is left to the nightly WSL2 cell.
- The first attempts of `simplified-schema`, `darkmatter-cli`, and
  `darkmatter-lsp` failed before any test ran: the build-wsl disk was full
  (`unable to write file`, `No space left on device`). After removing the
  stopped run's folders, a stray `target/target` (6.2 GB, untouched since
  Dec 10), and the clone's `debug/incremental` (18 GB), all three passed
  on rerun. Recorded in `.claude/skills/os/build-hosts.md`.
- No OS has a failing test, so `os-failing` is not set on the spec.

### Phase 6 status

Implementation complete, ready for review. Every plan task is checked off;
`completed-phase: 6` and `implemented: true` are set on the plan and log,
and `implemented: true`, `implemented-by: "claude/opus"` on the spec.
