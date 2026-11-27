---
spec: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/spec.md"
plan: "tree-hugger/features/2026-11-26-blast-radius/plan.md"
implemented_by: "claude/opus"
started_phase: "1"
source_files_during_phase_1:
  - sniff/lib/src/error.rs
  - sniff/lib/src/filesystem/mod.rs
  - sniff/lib/src/filesystem/git/mod.rs
  - sniff/lib/src/filesystem/git/types.rs
  - sniff/lib/src/filesystem/git/status.rs
  - sniff/lib/src/filesystem/git/changed_paths.rs
  - sniff/lib/src/filesystem/git/git_path.rs
  - sniff/lib/src/filesystem/git/committed_tree.rs
  - sniff/lib/src/filesystem/git/changed_paths_tests.rs
  - sniff/lib/src/filesystem/git/index_reads_tests.rs
  - sniff/lib/src/filesystem/git/observe_changed_paths_tests.rs
  - sniff/lib/tests/l1/committed_tree.rs
  - tree-hugger/cli/src/main.rs
  - tree-hugger/cli/src/changed.rs
  - tree-hugger/cli/tests/changed/main.rs
  - tree-hugger/cli/tests/changed/bases.rs
  - tree-hugger/cli/tests/changed/cache.rs
  - tree-hugger/cli/tests/changed/empty.rs
  - tree-hugger/cli/tests/changed/failure.rs
  - tree-hugger/cli/tests/changed/index_corruption.rs
  - tree-hugger/cli/tests/changed/ownership.rs
  - tree-hugger/cli/tests/changed/parser.rs
  - tree-hugger/cli/tests/changed/paths.rs
  - tree-hugger/cli/tests/changed/selection.rs
  - tree-hugger/cli/tests/changed/type_changes.rs
  - tree-hugger/cli/tests/symbols/grouping_reports.rs
docs_updated_during_phase_1:
  - sniff/docs/sniff-library-architecture.md
  - sniff/docs/dependencies.md
  - sniff/lib/README.md
  - tree-hugger/docs/cli.md
  - tree-hugger/docs/symbol-reports.md
  - tree-hugger/docs/symbol-reports/changed-files.md
  - tree-hugger/docs/symbol-reports/package-stats.md
  - tree-hugger/docs/cache-design/entry-format.md
  - tree-hugger/docs/testing.md
  - tree-hugger/README.md
  - tree-hugger/cli/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
  - .claude/skills/sniff/SKILL.md
  - .claude/skills/sniff/architecture.md
  - .claude/skills/tree-hugger/SKILL.md
  - .claude/skills/tree-hugger/cli-architecture.md
  - .claude/skills/os/windows-paths.md
source_files_during_phase_2:
  - Cargo.lock
  - tree-hugger/cli/src/main.rs
  - tree-hugger/cli/src/scan.rs
  - tree-hugger/cli/tests/changed/cache.rs
  - tree-hugger/cli/tests/changed/main.rs
  - tree-hugger/cli/tests/cli.rs
  - tree-hugger/cli/tests/command_feedback.rs
  - tree-hugger/cli/tests/fixtures/golden/symbols.json
  - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
  - tree-hugger/cli/tests/level2_declarations.rs
  - tree-hugger/cli/tests/level2_god_files.rs
  - tree-hugger/cli/tests/lint_severity_agreement.rs
  - tree-hugger/cli/tests/symbols/cache_lexical.rs
  - tree-hugger/cli/tests/symbols/cache_lookup.rs
  - tree-hugger/cli/tests/symbols/cache_robustness.rs
  - tree-hugger/cli/tests/symbols/cache_upgrade.rs
  - tree-hugger/cli/tests/symbols/filters.rs
  - tree-hugger/cli/tests/symbols/grouping_acceptance.rs
  - tree-hugger/cli/tests/symbols/main.rs
  - tree-hugger/cli/tests/symbols/refs.rs
  - tree-hugger/cli/tests/symbols/spelling.rs
  - tree-hugger/lib/Cargo.toml
  - tree-hugger/lib/src/analysis/mod.rs
  - tree-hugger/lib/src/cache/mod.rs
  - tree-hugger/lib/src/cache/stored_evidence.rs
  - tree-hugger/lib/src/cache/symbol_cache.rs
  - tree-hugger/lib/src/file/mod.rs
  - tree-hugger/lib/src/file/query.rs
  - tree-hugger/lib/src/file/source_file.rs
  - tree-hugger/lib/src/file/tree_file/definitions.rs
  - tree-hugger/lib/tests/l1/cache_tests.rs
  - tree-hugger/lib/tests/l1/file_identity.rs
  - tree-hugger/lib/tests/l1/main.rs
  - tree-hugger/lib/tests/l1/reexports_equivalence.rs
  - tree-hugger/lib/tests/l1/symbols_cache.rs
  - tree-hugger/lib/tests/l1/symbols_cache_imports.rs
  - tree-hugger/lib/tests/l1/symbols_cache_lexical.rs
  - tree-hugger/lib/tests/l1/symbols_flags.rs
  - tree-hugger/lib/tests/l1/symbols_generics.rs
  - tree-hugger/lib/tests/l1/symbols_name_identity.rs
  - tree-hugger/lib/tests/l1/symbols_query_filters.rs
  - tree-hugger/lib/tests/l1/symbols_reexports.rs
  - tree-hugger/lib/tests/l1/symbols_reexports_go_lua.rs
  - tree-hugger/cli/src/cache_command.rs
  - tree-hugger/cli/tests/symbols/cache_command.rs
  - tree-hugger/lib/src/cache/database.rs
  - tree-hugger/lib/src/cache/sections.rs
  - tree-hugger/lib/src/cache/storage/evidence.rs
  - tree-hugger/lib/src/cache/storage/mod.rs
  - tree-hugger/lib/src/cache/storage/records.rs
  - tree-hugger/lib/src/cache/store/mod.rs
  - tree-hugger/lib/src/cache/store/reader.rs
  - tree-hugger/lib/src/cache/store/schema.rs
  - tree-hugger/lib/src/cache/store/tests.rs
  - tree-hugger/lib/src/cache/store/writer.rs
  - tree-hugger/lib/src/cache/testing.rs
  - tree-hugger/lib/tests/l1/cache_store.rs
docs_updated_during_phase_2:
  - docs/dependencies.md
  - tree-hugger/README.md
  - tree-hugger/cli/README.md
  - tree-hugger/docs/cache-design.md
  - tree-hugger/docs/cache-design/entry-format.md
  - tree-hugger/docs/cache-design/lookup.md
  - tree-hugger/docs/cache-design/robustness.md
  - tree-hugger/docs/cli.md
  - tree-hugger/docs/dependencies.md
  - tree-hugger/docs/library.md
  - tree-hugger/docs/overview.md
  - tree-hugger/docs/reexports.md
  - tree-hugger/docs/references.md
  - tree-hugger/docs/references/hug-refs.md
  - tree-hugger/docs/references/identity-and-written-names.md
  - tree-hugger/docs/references/upgrading-from-schema-4.md
  - tree-hugger/docs/symbol-kinds-and-visibility/scope-and-qualified-names.md
  - tree-hugger/docs/symbol-records/file-index.md
  - tree-hugger/docs/symbol-records/versions.md
  - tree-hugger/docs/symbol-reports.md
  - tree-hugger/docs/symbol-reports/json-reports.md
  - tree-hugger/docs/symbol-reports/selectors.md
  - tree-hugger/docs/testing.md
  - tree-hugger/lib/README.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
  - .claude/skills/tree-hugger/SKILL.md
  - .claude/skills/tree-hugger/analysis-pipeline.md
  - .claude/skills/tree-hugger/api-reference.md
  - .claude/skills/tree-hugger/cache.md
  - .claude/skills/tree-hugger/cli-architecture.md
  - .claude/skills/tree-hugger/testing.md
packages:
  - sniff
  - tree-hugger-cli
  - tree-hugger
message_to_agent: |-
  Phase 3 added `tree_hugger::change` (`lib/src/change/`): `facts.rs` (per-declaration fingerprints,
  `Capability::Comparison`, its own `SectionKind::Comparison` cache section with `COMPARISON_REVISION`),
  `matching.rs` (pairing, classes, rename hints, Histogram file hunks) and `compare.rs`
  (`compare_changes(ChangeRequest) -> ChangeReport`). For Phase 4, `ChangeReport` already has what the
  blast report lists: per file `changes` (Added/Removed/Modified, `classes`, both `ChangeSide`s with ID
  and raw span, the record, `likely_rename`), `file_level` (uncovered ranges; `moved: true` for an exact
  move), `errors` (`ChangeFileError` per side), the pinned `ResolvedChangedBase`, and the retained
  current `SourceFile` (`FileComparison::current_source`) so a references query on the same run does
  not reread the file. The CLI's `--changed` path is `cli/src/changed.rs::compare` ->
  `change_selection.rs`; reuse that, not a second capture. Open items handed to you:
  (1) `cli/src/grouping.rs` still imports Sniff (`GitRepo::discover`, `detect_repo_structure_or_root_package`)
  for `--stats` package attribution, so `sniff` is still in `cli/Cargo.toml [dependencies]`; port it
  onto the package inventory you build in "Index package evidence" and drop the dependency then.
  (2) `admits_deleted` does not check package or workspace boundaries yet (plan rule 7); add it with
  the inventory. (3) `analysis::counters::count_base_inventory_walk` has no caller
  (`#[allow(dead_code)]`); call it at the inventory walk and remove the attribute. (4) The strict
  manifest loaders (`package/manifest.rs`) have no production caller; the old lenient
  `has_package_manifest`/`find_package_root` are unchanged. `EXTRACTOR_REVISION` is 57 (whole-member
  field/variant spans); bump it with any record change and add a `cache_upgrade.rs` row. Every CLI test
  sets `TREE_HUGGER_DB`. L2 declaration views live in `cli/tests/level2_declarations.rs`
  (`declaration_view_tests!` runs each on tmux, WezTerm and Kitty).
decisions_for_review:
  - |-
    The base metadata field `merge_base` is a yes/no flag saying whether `commit_id` is a merge base
    (the `upstream` and `default` forms) rather than a commit ID of its own. The plan lists the field
    names but not their types. In merge-base mode the commit used is the merge base, so a second ID
    would only repeat `commit_id`. The alternative (an optional merge-base ID beside the selected
    ref's tip ID) would tell a reader which tip was used, at the cost of a second commit field. Changing
    it means editing `ResolvedChangedBase` in Sniff and the few tests that read it; nothing in `hug`
    reads it yet.
  - |-
    On Windows, `GitPath::to_native_path` rejects any name shaped like an 8.3 short name (one to six
    characters, `~`, digits, an optional extension of up to three characters, for example `GIT~1` or
    `PROGRA~1`), not only Git's own `.git` aliases. The plan asked to reject NT forms "that could alias
    another entry", and any such name can alias a long name when short names are enabled. The
    trade-off is that a rare legitimate file named like `notes~1.md` is reported as an
    unrepresentable path on Windows. The narrower choice (reject only `git~N`) would need a one-line
    change in `is_short_name_form` and its test table.
  - |-
    `observe_changed_paths` (the new API that later symbol comparison will use) runs its status walk
    with content filters removed, while `changed_paths` (file-only selection, used by today's
    `--changed`/`--changed-files`) keeps `git status` behavior. The plan describes a shared private
    implementation with an explicit policy but does not say which public method carries which policy.
    The alternative is exposing the policy as a parameter on one public method. If reviewers prefer
    that, both methods collapse into one call with an option; callers in `hug` change by one argument.
  - |-
    A non-symbolic `refs/remotes/origin/HEAD` (pointing straight at a commit) is accepted for
    `default`, with `selected_ref` set to `refs/remotes/origin/HEAD`. The spec speaks of the symbolic
    ref and its target. Rejecting the direct form would be stricter but would fail on repositories
    where tooling wrote the ref directly. Rejecting it would be a small change in `default_branch_ref`.
  - |-
    In a shallow repository, a merge-base search that finds exactly one base is trusted, while any
    walk error or a count other than one is reported as incomplete history. The plan says a walk that
    reaches a shallow boundary "without a unique reliable result" is incomplete. gix does not report
    whether the walk reached the boundary, so the implementation cannot tell a unique base found
    inside the boundary from one found next to it. The stricter alternative (refuse every merge-base
    form in a shallow repository) would block common CI checkouts.
  - |-
    Base resolution now runs before the status walk. When a repository has both index conflicts and a
    base that cannot be resolved, the base error is reported instead of the conflict error (previously
    the conflict error came first). This avoids a status walk that cannot be used. Restoring the old
    order means moving the status walk above `resolve_base` in `GitRepo::observe`.
  - |-
    `docs`/`metrics` are stored inside the item and local record sections, not as a separate
    docs/metrics section as plan rule 11 lists. Every command that reads records needs them, so a
    separate section would cost a second read on every warm hit without ever being skipped. Splitting it
    out later is a new section kind and a wire change, with no change to callers.
  - |-
    Test-file classification is not part of the analysis key, although plan rule 10 lists it. It is
    applied to records after lookup, and the Rust rule reads the filesystem (an ancestor `tests/`
    directory or a `#[cfg(test)]` parent module), so putting it in the key would make byte-identical files
    in different places stop sharing an analysis. Identical `helper.go` and `helper_test.go` therefore
    share one stored analysis, and each is classified on read. The alternative is to add the
    classification to `FingerprintInputs`. That also needs a filesystem probe before every lookup.
  - |-
    The storage DTOs reuse the public unit enums (`SymbolKindV2`, `SymbolScope`, `Capability`,
    `VisibilityLevel`, …) instead of mirroring each as a storage enum. Wire-pin tests in
    `storage/records.rs` fail when a variant is reordered or inserted, which would otherwise silently
    change stored codes. A full mirror would remove that coupling at the cost of about 30 duplicated
    enums and their conversions.
  - |-
    `tree_hugger::cache::testing` is a `#[doc(hidden)] pub` module compiled in every build, not a
    `cfg(test)` or feature-gated one, because the integration suites in `lib/tests` and `cli/tests` are
    separate crates and need it. It exposes the storage layout and is documented as unstable. The
    alternative is a `testing` cargo feature that the test targets enable.
  - |-
    A query reads the `Locals` section only when it needs references or its scope filter could select
    a local (`SymbolQuery::may_select_scope`). A declarations query limited to items and members decodes
    neither the locals nor the occurrences. Evidence validation therefore runs only when the locals were
    read, since it needs the full record set.
  - |-
    A database that cannot be opened is reported through a new `CacheMiss::Unavailable(reason)`
    lookup, with the correct uncached result and no write. `hug --verbose` prints it once per run
    (`cache: uncached fallback: …`) rather than once per file. The never-constructed `CacheMiss::Unreadable`
    variant was removed.
  - |-
    When a stored analysis is refused (damaged, missing a section), it is replaced by the refusing
    query's own result, which can cover less than the refused analysis claimed. For example, a complete
    analysis missing its `Occurrences` row becomes a references-only one, so the next complete query
    parses again. Results stay correct. The alternative is widening the replacing analysis to the refused
    one's coverage, at the cost of extra passes on the query that found the damage.
  - |-
    A stale or invalidated projection is rebuilt only when its analysis is rewritten. A hit, or a
    publish whose coverage the stored analysis already covers (`KeptStored`), leaves the projection
    alone, so a name lookup reports `NameMatch::Unknown` for that analysis until then. Plan rule 12 says
    "rebuild it atomically" without saying when. The alternative is for the writer to rebuild the
    projections on `KeptStored`, which needs the decoded index in the write path.
  - |-
    Failures that only JSON text could express (an absent versus a `null` field, a duplicate key,
    trailing text, a string where a number is stored) were dropped from the ported cache-robustness
    suites, because the positional postcard form cannot hold them. Their place is taken by
    damaged-frame cases (checksum, length, truncation, trailing bytes, wire version, generation, a
    column of the wrong SQLite type) and by asserting that the test helper refuses to store such a
    shape.
  - |-
    If recomputing the union for an incomparable write fails, `SymbolCache::query` returns that
    analysis error as the query's error. The retry re-analyzes the retained source, so a failure there
    is the same failure an uncached query would report. Keeping the already-computed narrower result and
    reporting the error as a write error would be the alternative.
  - |-
    Phase 3: Git EOL treatment is applied by converting the current bytes with Sniff's `EolReader`
    before comparison, and the converted bytes are analyzed as their own `SourceFile`, so they have
    their own content key and comparison row; `CrMap` maps the facts' offsets back to the raw bytes
    (starts after a removed CR, ends before it). The plan asked that a change in EOL treatment select
    its own comparison row without invalidating other sections. This does that through the content
    key rather than an EOL field in section identity, at the cost of a second analysis for a converted
    file (records still come from the raw bytes). The alternative stores the EOL mode in the comparison
    section's identity and analyzes once; that is a `compare.rs::analyze_side` and storage change.
  - |-
    Phase 3: `sniff` stays in `tree-hugger/cli/Cargo.toml [dependencies]`. The plan assumed the only
    direct Sniff use left in the CLI was `changed.rs` (now library-only), but `cli/src/grouping.rs` uses
    Sniff's repository and package discovery for `--stats` grouping. Wrapping those calls in the library
    now would be a pass-through with no other caller; Phase 4's package inventory is the natural boundary,
    so the port and the dependency removal are handed to Phase 4 in `message_to_agent`.
  - |-
    Phase 3: Exact-move pairing searches only the captured eligible set: a deleted and an added file with
    the same language and identical bytes, each unique. Candidates outside the scan's file filters are
    not considered, so with `--file` narrowing, a move whose other side is filtered out is reported as a
    removal or addition. Widening it would need a capture over unfiltered paths.
  - |-
    Phase 3: Under `--changed`, `classes` shows an unchanged container of a changed member as a dim
    `[in class Shape]` context line, the form `--tree` already uses, and drops its field lists; it has no
    `changes_by_id` entry and is not counted. The spec says to show it "as context" without saying how.
    The alternative keeps the ordinary class row and marks it only in JSON; that is one branch in
    `render.rs::classes`.
  - |-
    Phase 3: Changes at the same position sort by change kind, so an in-place rename lists the addition
    before the removal. Ordering is current position for additions and modifications and base position
    for removals, then kind, then ID (`compare.rs::change_order`).
  - |-
    Phase 3: Pre-existing test defects fixed while gating. (a) The L2 marker scoping failed in this
    worktree because a typed command line exactly filled the tmux pane and `capture-pane -J` joined the
    begin marker onto it; `ReportMarkers::wrap` now prints an empty line before the begin marker.
    (b) Sniff's EOL reader test fixtures now pin `core.autocrlf=false` in `init_repo`, since Git for
    Windows sets it to true system-wide (it failed on the Windows rig). (c) An unused `TagEnd` import on
    Windows in `cli/tests/symbols/export_controls.rs` is now `cfg(unix)`.
  - |-
    Phase 3 (Sniff EOL reader): a bad `core.eol` value is a typed `InvalidGitConfig` error, while Git
    silently ignores it; `core.eol` accepts any case, as Git does; `[core] eol` without a value is refused
    where Git treats it as unset. A bad `core.autocrlf` is an error in Git too. The alternative is
    treating a bad or valueless `core.eol` as unset, which matches Git exactly.
  - |-
    Phase 3 (Sniff EOL reader): attribute precedence (`text`, `eol`, legacy `crlf`) is a copy of
    gix-filter's private logic, pinned to gix 0.90, because a drivers-cleared `gix::filter::Pipeline`
    would also apply `ident` and `working-tree-encoding`, which the spec forbids. Calls share one
    `Mutex` around a cloned repository; the alternative (a `ThreadSafeRepository` with an attribute stack
    per call) rereads the global attribute files on every call. `EolConversion` is `#[non_exhaustive]`.
  - |-
    Phase 3 (comparison facts): `complete_index()` leaves `Capability::Comparison` out, so `--json-full`
    and `symbol_index_v2` do not compute facts they never serialize. `COMPARISON_REVISION` is stored in
    the section and a mismatch is a miss, because the analysis key does not cover the fact code; bump it
    with any change to how facts are computed. Facts reuse the query's own definitions run when it
    selects every kind; a narrower query runs a second definitions pass.
  - |-
    Phase 3 (comparison facts): a declaration owns the larger of its anchor and declaration nodes, climbed
    through Python `decorated_definition`, ECMAScript `export_statement`, C++ `template_declaration` and
    a Rust item's outer attribute run. A node that lost a nested member drops its anonymous `,`/`;`
    children, and in `text` each run of dropped syntax plus its layout becomes one marker byte, so member
    insertion is not a formatting change of the container. `doc_span` is the hull of the doc nodes; Go
    docs supplied by a later equal-priority capture are hashed but not located as nodes.
  - |-
    Phase 3 (capture): present changed paths are admitted by membership in today's full scan of the scan
    root (exact, one walk per capture) rather than a per-path rule check that would have to copy every
    walker rule. Symbolic links are dropped unless they replace a regular file or an explicit alias names
    them (then a side error). A name this host cannot spell gets `current: Absent` and `base: Error` with
    no blob read. Base ignore-file errors are fatal; an unreadable global excludes file is ignored, as in
    the scanner. `ChangedCheckout::base()` returns an `Option` (`None` under `StatusPolicy::FileOnly`).
  - |-
    Phase 3 (capture and manifests): deleted-path eligibility does not yet check package boundaries (plan
    rule 7), and the strict Cargo/Node manifest loaders have no production caller; the lenient
    `has_package_manifest`/`find_package_root` keep their JSON5 behavior. Both belong with Phase 4's
    package inventory. A Node `exports` array or an unknown condition makes the whole field `Unsupported`;
    a Cargo manifest with neither `[package]` nor `[workspace]` is a located error.
  - |-
    Phase 3 (member spans, `EXTRACTOR_REVISION` 57): a field's or variant's `declaration_span` is the
    grammar node of the whole member (Java/C# annotations included, Rust outer attributes excluded).
    Several names in one declaration (`int a, b;`, Swift `case a(Int), b`) share the statement's span and
    are told apart by `name_span`, so an edit to one such name's payload or initializer also marks the
    others as `signature` changes. Listings break equal-span ties by name start, which makes the record-ID
    tie-break effectively unreachable. Occurrence ownership is unchanged: a reference in a field's type
    is owned by the enclosing callable or the file.
source_files_during_phase_3:
  - sniff/lib/src/error.rs
  - sniff/lib/src/filesystem/mod.rs
  - sniff/lib/src/filesystem/git/mod.rs
  - sniff/lib/src/filesystem/git/tracked_state.rs
  - sniff/lib/src/filesystem/git/eol_reader.rs
  - sniff/lib/src/filesystem/git/eol_reader_tests.rs
  - Cargo.lock
  - tree-hugger/lib/Cargo.toml
  - tree-hugger/lib/src/lib.rs
  - tree-hugger/lib/src/change/mod.rs
  - tree-hugger/lib/src/change/facts.rs
  - tree-hugger/lib/src/change/matching.rs
  - tree-hugger/lib/src/change/compare.rs
  - tree-hugger/lib/src/cache/mod.rs
  - tree-hugger/lib/src/cache/database.rs
  - tree-hugger/lib/src/cache/sections.rs
  - tree-hugger/lib/src/cache/symbol_cache.rs
  - tree-hugger/lib/src/cache/testing.rs
  - tree-hugger/lib/src/cache/storage/mod.rs
  - tree-hugger/lib/src/cache/storage/records.rs
  - tree-hugger/lib/src/cache/storage/comparison.rs
  - tree-hugger/lib/src/analysis/mod.rs
  - tree-hugger/lib/src/analysis/coverage.rs
  - tree-hugger/lib/src/analysis/counters.rs
  - tree-hugger/lib/src/shared/schema_v2/mod.rs
  - tree-hugger/lib/src/file/mod.rs
  - tree-hugger/lib/src/file/query.rs
  - tree-hugger/lib/src/file/source_file.rs
  - tree-hugger/lib/src/file/tree_file.rs
  - tree-hugger/lib/src/file/extract/doc_comments.rs
  - tree-hugger/lib/src/package/mod.rs
  - tree-hugger/lib/src/package/checkout.rs
  - tree-hugger/lib/src/package/capture.rs
  - tree-hugger/lib/src/package/manifest.rs
  - tree-hugger/lib/src/package/tree_package.rs
  - tree-hugger/lib/src/scanner.rs
  - tree-hugger/lib/tests/l1/main.rs
  - tree-hugger/lib/tests/l1/change_compare.rs
  - tree-hugger/lib/tests/l1/changed_capture.rs
  - tree-hugger/lib/tests/l1/manifest_loaders.rs
  - tree-hugger/lib/tests/l1/comparison_facts.rs
  - tree-hugger/lib/tests/l1/symbols_member_spans.rs
  - tree-hugger/lib/tests/l1/cache_store.rs
  - tree-hugger/lib/tests/l1/cache_tests.rs
  - tree-hugger/lib/tests/l1/symbols_cache.rs
  - tree-hugger/lib/tests/l1/symbols_query.rs
  - tree-hugger/lib/tests/l1/symbols_reexports.rs
  - tree-hugger/cli/Cargo.toml
  - tree-hugger/cli/src/main.rs
  - tree-hugger/cli/src/changed.rs
  - tree-hugger/cli/src/change_selection.rs
  - tree-hugger/cli/src/declarations.rs
  - tree-hugger/cli/src/declarations_grouping_tests.rs
  - tree-hugger/cli/src/classes.rs
  - tree-hugger/cli/src/render.rs
  - tree-hugger/cli/src/report.rs
  - tree-hugger/cli/src/scan.rs
  - tree-hugger/cli/src/order.rs
  - tree-hugger/cli/tests/changed/main.rs
  - tree-hugger/cli/tests/changed/declarations.rs
  - tree-hugger/cli/tests/changed/parser.rs
  - tree-hugger/cli/tests/level2_declarations.rs
  - tree-hugger/cli/tests/support/terminal_report.rs
  - tree-hugger/cli/tests/symbols/terminal_scope.rs
  - tree-hugger/cli/tests/symbols/export_controls.rs
  - tree-hugger/cli/tests/symbols/cache_upgrade.rs
  - tree-hugger/cli/tests/symbols/order.rs
  - tree-hugger/cli/tests/symbols/reports.rs
  - tree-hugger/cli/tests/symbols/export_prose_markdown.rs
  - tree-hugger/cli/tests/fixtures/golden/symbols.json
  - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
  - tree-hugger/cli/tests/fixtures/golden/symbols.plain
  - tree-hugger/cli/tests/fixtures/golden/symbols.markdown
  - tree-hugger/cli/tests/fixtures/golden/symbols.prose
  - tree-hugger/cli/tests/fixtures/golden/symbols.tree
  - tree-hugger/cli/tests/fixtures/golden/symbols.tsv
  - tree-hugger/cli/tests/fixtures/golden/symbols-signatures-full.plain
docs_updated_during_phase_3:
  - docs/dependencies.md
  - sniff/docs/sniff-library-architecture.md
  - tree-hugger/cli/README.md
  - tree-hugger/docs/cli.md
  - tree-hugger/docs/dependencies.md
  - tree-hugger/docs/library.md
  - tree-hugger/docs/overview.md
  - tree-hugger/docs/release-notes.md
  - tree-hugger/docs/cache-design/entry-format.md
  - tree-hugger/docs/cache-design/lookup.md
  - tree-hugger/docs/cache-design/robustness.md
  - tree-hugger/docs/symbol-records/fields.md
  - tree-hugger/docs/symbol-records/file-index.md
  - tree-hugger/docs/symbol-reports.md
  - tree-hugger/docs/symbol-reports/changed-files.md
  - tree-hugger/docs/symbol-reports/json-reports.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
  - .claude/skills/sniff/SKILL.md
  - .claude/skills/sniff/architecture.md
  - .claude/skills/tree-hugger/SKILL.md
  - .claude/skills/tree-hugger/analysis-pipeline.md
  - .claude/skills/tree-hugger/api-reference.md
  - .claude/skills/tree-hugger/cache.md
  - .claude/skills/tree-hugger/cli-architecture.md
  - .claude/skills/tree-hugger/extraction.md
  - .claude/skills/tree-hugger/query-system.md
  - .claude/skills/tree-hugger/testing.md
---

# Implementation Log for 2026-11-26-blast-radius (6 phases)

## Phase 1

- Started Phase 1 (base resolution): Wave 1 "Pin Git bases" in Sniff, then "Add file selector" in `hug`.

### Pin Git bases (Sniff)

- `ChangedBase` gained `Head`, `Upstream`, `DefaultBranch`, `from_token` (only lowercase
  `head`/`upstream`/`default` are keywords) and `label()` (`head` for an omitted base).
- New `sniff/lib/src/filesystem/git/changed_paths.rs`: `GitRepo::observe_changed_paths(base) ->
  ChangedPaths { base: ResolvedChangedBase { requested, selected_ref, commit_id, merge_base }, paths:
  Vec<GitPath> }`. One `head_id_opt`, one base resolution, one status walk pinned with gix
  `Platform::head_tree` to that HEAD's tree (empty-tree id when unborn), and the optional tip diff
  against the same HEAD. `changed_paths` moved here as the file-only projection
  (`GitPath::to_native_path`), so `working_state` keeps its existing contract.
- Status policy: a private `StatusFilters::{Configured, Disabled}`. `observe_changed_paths` clones the
  repo and removes every `filter` section from `config_snapshot_mut` before its walk; `changed_paths`
  and `working_state` keep the configured pipeline. The configuration on disk is never written.
- Upstream: `branch.<name>.remote = .` → `branch_remote_ref_name`; otherwise
  `branch_remote_tracking_ref_name` (fetch direction). Default: symbolic `refs/remotes/origin/HEAD` and
  its existing target. Merge base: `merge_bases_many(HEAD, &[tip])`, exactly one result required.
  New typed errors `NoUpstream`, `BaseNeedsBranch`, `MissingBaseRef`, `NoMergeBase`,
  `IncompleteHistory` (shallow), `MultipleMergeBases`.
- New `git_path.rs`: `GitPath` (byte-native, validated components, `as_bytes`, `escaped`, checked
  `to_native_path`). Windows rules (`windows_component_problem`) compile under
  `cfg(any(not(unix), test))` so Linux tests exercise them; the projection also compares
  `biscuit_file::PathIdentity` components with the Git components.
- `CommittedTreeSnapshot::{read_git_path, entries_under}` plus `CommittedTreeEntry` and
  `CommittedEntryKind`; `read_file` now shares the byte-component reader.
- `status.rs`: `status_platform`/`status_iter`/`classify_status_paths` take an optional pinned head tree;
  `collect_path_status_at` is the pinned variant (the unpinned `collect_path_status` is now test-only).

Requirement-to-test mapping (Sniff, all L1 in-process at the public API, F2 real Git repos via git2):

| Requirement | Tests |
| --- | --- |
| keyword parsing, label | `observe::only_the_three_lowercase_keywords_are_keywords` |
| head/omitted pin HEAD, projection equality | `observe::head_forms_pin_head_and_report_it` |
| unborn: empty base; uppercase `HEAD` fails | `observe::head_forms_on_an_unborn_head_are_the_empty_tree`, `index_reads::linked_indexes_…` |
| explicit tag/annotated tag/branch/full and short SHA/expression, `refs/heads/head`, `selected_ref` | `observe::explicit_refs_report_the_ref_they_resolve_through` |
| local upstream, divergence uses merge base | `observe::local_upstream_uses_the_merge_base_not_the_tip` |
| remote upstream via fetch refspec mapping | `observe::remote_upstream_maps_merge_through_the_fetch_refspec` |
| missing upstream / missing tracking ref / detached | `observe::upstream_failures_are_typed_and_distinct` |
| unborn for both merge-base forms | `observe::merge_base_forms_need_a_head_commit` |
| default: missing, dangling, resolved, detached OK | `observe::default_uses_origin_head_target_and_its_merge_base` |
| unrelated histories | `observe::unrelated_histories_have_no_merge_base` |
| criss-cross | `observe::criss_cross_history_reports_every_best_merge_base` |
| shallow (negative and positive control) | `observe::shallow_history_without_a_reachable_base_is_incomplete`, `observe::shallow_history_with_a_reachable_unique_base_resolves` |
| one status walk, zero blob loads, zero diffs, every base form | `observe::every_base_form_is_one_status_walk_and_no_blob_reads` |
| conflicts anywhere, every form | `observe::conflicts_anywhere_fail_every_base_form` |
| corrupt/absent/empty index | `index_reads::*` (observe added to `assert_readers_reject`, the controls and the linked-index matrix) |
| linked worktree own HEAD/branch/index | `observe::a_linked_worktree_observes_its_own_head_branch_and_index` |
| filter sentinel (status alone) with control | `observe::the_observation_status_walk_runs_no_filter_driver` (unix) |
| byte-exact paths | `observe::non_utf8_paths_stay_byte_exact_in_the_observation`, `git_path::tests::*` |
| Windows component rules | `git_path::tests::windows_component_rules` (runs everywhere), `windows_projection_rejects_unrepresentable_components` (Windows only) |
| `read_git_path`/`entries_under` | `l1 committed_tree::entries_under_*`, `read_git_path_reads_names_read_file_cannot_spell`; `observe::observed_paths_read_back_from_the_pinned_base_tree` |

Sniff gates: `just lint` clean; `just test` 3836 passed, 33 skipped, none at or above 5 s.

### Add file selector (`hug`)

- `cli/src/main.rs::ChangedArgs` now carries `--changed[=BASE]` and `--changed-files[=BASE]`, both
  `require_equals`, non-empty-value parsers that name their own flag, `conflicts_with` each other and
  `--prelude`. Help documents the `head`/`upstream`/`default`/ref base forms.
- `cli/src/changed.rs::ChangedRequest` became `{ flag: ChangedFlag, base: Option<String> }`; the base
  maps through `ChangedBase::from_token`, a bare flag stays `Omitted`. Every message (parser,
  ownership, Git failure) uses the flag the user wrote. `failure()` appends `{flag}=default` for
  `NoUpstream` and `{flag}=<ref>` for the other merge-base errors. Both flags still route to
  `changed::resolve` and select files with the existing scan/ownership rules (`changed_paths`, the
  configured-filter projection).
- Tests: every existing changed-file CLI assertion in `cli/tests/changed/` and
  `cli/tests/symbols/grouping_reports.rs` moved to `--changed-files`. Old-spelling coverage:
  `parser::the_original_flag_still_selects_files` (bare, `=head`, `=main`, `=HEAD` equal to the new
  spelling), `parser::both_flags_conflict_with_prelude`, `parser::the_two_flags_conflict`,
  `parser::an_empty_value_is_an_argument_error_for_either_flag`, the help test, and
  `only_the_declaration_commands_accept_the_flag`. New `changed/bases.rs` (F3, the real `hug` binary in
  scratch Git repos): `upstream`/`default` select only the branch's own work for both flags, `head` on
  unborn is the empty base while `HEAD` fails, and keyword failures exit 1 with the suggested
  `{flag}=default` / `{flag}=<ref>` and empty stdout. Unit tests in `changed.rs` cover display, base
  mapping for both flags, flag-named ownership errors and the hint table.
- Docs: `tree-hugger/docs/cli.md`, `docs/symbol-reports/changed-files.md` (base table, merge-base and
  failure guidance, `--changed` marked **planned** to become declaration-level), and the
  `--changed-files` spelling in `docs/symbol-reports.md`, `docs/testing.md`,
  `docs/cache-design/entry-format.md`, `docs/symbol-reports/package-stats.md`, `README.md`,
  `cli/README.md`. Skills: `.claude/skills/tree-hugger/{SKILL,cli-architecture}.md`.

Input robustness (Git config row, Phase 1 fields `branch.<name>.remote`/`merge`, fetch refspecs,
`origin/HEAD`): default outcome is a located typed error before any status walk. Exceptions tested in
`observe::upstream_configuration_shapes_have_distinct_outcomes` (control; absent merge and a remote
without fetch refspecs → `NoUpstream`; empty merge value → `SniffError::Git` "upstream") and
`default_uses_origin_head_target_and_its_merge_base` (absent, dangling, valid). The EOL cells of this
row belong to the Phase 3 EOL reader. The corrupt-index absent/empty/malformed distinctions are
preserved and extended to `observe_changed_paths` in `index_reads`. Smell audit over the new code: no
`#[serde(default)]`, `unwrap_or_default`, `filter_map(..as_str())` or `.ok()` on a load-bearing read;
`named_ref` only skips the ref-name lookup for tokens that are not valid ref names, and its lookup
errors propagate.

Gates: tree-hugger `just lint` clean; `just test` 5843 passed, none at or above 5 s. Dependents:
darkmatter's committed-tree and config tests (100, `-E 'test(/config_load|config_permission|config_fields|config_migration|committed/)'`)
pass; tree-hugger-cli is the only consumer of `changed_paths`/`ChangedBase`, and a repository-wide search
found no exhaustive match on `SniffError` or `ChangedBase` outside sniff and tree-hugger.

### Cross-OS check (Windows)

The Windows branch of `GitPath::to_native_path` never compiles on Linux, so both touched packages ran
`just cross-check <package> --os windows`.

- Attempt 1, `sniff`: 2736/2737 passed. `changed_paths_tests::non_ascii_and_spaced_paths_survive`
  failed because the Windows projection joined components with `\` where the old lossy projection kept
  Git's `/`. That also mattered beyond the test: `working_state` hashes the projected path so its id is
  equal across OSes. Fix: the Windows projection validates each component and keeps Git's spelling
  (`/`). `git_path::tests::native_projection_keeps_every_component_in_git_spelling` now asserts the
  string on every OS. Recorded the trap in `.claude/skills/os/windows-paths.md` (item 16).
- Attempt 2, `sniff`: 2737 passed, 28 skipped. `tree-hugger-cli`: 2732 passed, 31 skipped.
- After the fix on Linux: sniff targeted run (37 tests: `git_path`, `non_ascii_and_spaced`,
  `observe::`, `working_state`) passed and `just lint` is clean. The change touched only a
  `cfg(not(unix))` function and one test, so the earlier full Linux `just test` still covers the Unix
  path. `os_failing` is not set.

Phase 1 complete: both plan tasks are checked off, gates are green, and no test is slow.

## Phase 2

- Started Phase 2 (sectioned SQLite store). Work split: storage DTOs (`cache/storage/`) and the
  database layer (`cache/store/`) were built by two parallel sub-agents against skeleton
  contracts; `SymbolCache`, the section codec (`cache/sections.rs`), the maintenance API
  (`cache/database.rs`), the hidden test API (`cache/testing.rs`), the analysis changes and the
  `hug cache` command were written alongside.
- Analysis now hands back the records of unselected kinds (`analysis::run_query_keeping_unselected`,
  `SourceFile::analyze_keeping_unselected`): stored links are locators (kind, in-file qualified
  name, ordinal), and a kind-narrowed result still links to records it does not keep.
- Export correction: `definitions.rs` decides `is_exported` once; a local is never exported now, so
  `TreeFile::{exports_from, exported_symbols}`, the complete index's export list and each local
  record's `visibility.is_exported` all drop the Rust locals of a `pub fn`. `EXTRACTOR_REVISION`
  bumped 55 → 56.
- Ported every cache suite to the database through the new `cache::testing` API: in `lib/tests/l1`
  `symbols_cache`, `symbols_cache_imports`, `symbols_cache_lexical`, `symbols_reexports`,
  `file_identity`, `symbols_query_filters` and the rest of the old `PersistentCache` callers; in
  `cli/tests` `symbols/{cache_robustness,cache_lookup,cache_upgrade,cache_lexical}` and
  `changed/cache`. `symbols/cache_package_boundaries` needed no change once its database was
  isolated. Cases that only JSON text can express were replaced by damaged-frame cases (see the
  decisions). Three parallel sub-agents did the porting, each verifying only its own slice.
- New `lib/tests/l1/cache_store.rs` covers:
  - cross-checkout sharing, with each checkout's own paths and IDs
  - locals of exported callables that never appear as exports
  - missing, other-generation, damaged and computed-empty sections
  - narrow-to-wide widening and projection-marker repair
  - the locked-database and non-database fallbacks
  - concurrent writers with incomparable coverage
  
  New `cli/tests/symbols/cache_command.rs` covers `hug cache path|clear|dump`, plus old JSON cache
  files staying byte-identical. `cache_upgrade` gained the revision-55 → 56 row.
- Every `hug` started by `cli/tests` sets `TREE_HUGGER_DB`. HOME isolation alone missed `cli.rs`,
  and an early unisolated run created `~/.tree-hugger.db` on this host. That run held only test data,
  and the file was deleted.
- Fixed a robustness bug the docs work found: a section or coverage column holding a value of
  another SQLite type (for example a TEXT payload) failed every read as "database unavailable", so
  the damaged row was never replaced. Reading the same column through rusqlite's owned `Value`
  panicked the reader thread on non-UTF-8 text. `store/reader.rs` and `store/writer.rs` now read
  those columns with `get_ref`, and treat a mistyped column like a missing row or an undecodable
  coverage. Test: `cache_store::a_column_of_another_type_is_refused_and_replaced`.
- Docs rewritten (`docs/cache-design.md` and its three detail pages, the `hug cache` section in
  `docs/cli.md`, the library, overview and dependency pages, and the READMEs), plus the
  `.claude/skills/tree-hugger` files. Collection and path inventory are described as **planned** from a
  user's point of view, because no command calls them before the blast-radius report. There is no
  `tree-hugger/docs/use-skills/`, so `just publish-skills` is not needed.
- Verification, run by me with no sub-agents running:
  - `just test` in `tree-hugger/`: 5896 passed, no slow tests; locally the slowest is about 2.2 s.
  - `just test-l2`: 31 passed.
  - `just lint`: clean, after fixing seven clippy findings in `cache_upgrade.rs`.
  - `just check-tier-coverage tree-hugger`: nothing stranded.
  - Nothing outside the area depends on `tree-hugger`.
  - `just cross-check --os windows`: `tree-hugger` 3136 passed and `tree-hugger-cli` 2738 passed.
    The rig reported tests at or above 5 s on Windows: 4 in the library and 60 in the CLI, most of
    them process-spawning CLI tests.

## Phase 3

- Started Phase 3 (changed symbols and declaration selection). Added the library dependencies first
  (`sniff` with default features off, `jsonc-parser` 0.33, `gix-imara-diff` 0.3, all already in the
  lockfile) so parallel work does not collide on `lib/Cargo.toml`.
- Work split across parallel sub-agents by file ownership: the Sniff end-of-line reader; the
  field/variant span correction and its revision bump; checkout ownership, changed-source capture,
  the CLI's move to the library boundary and the strict manifest loaders; comparison facts and the
  `Comparison` capability and stored section. Matching, `compare_changes` and the declaration
  `--changed` selector were written afterwards against their interfaces.
- **Capture comparison inputs.** Sniff gained `GitRepo::eol_reader()` → `EolReader::to_git`, which
  applies Git's EOL rules (`core.autocrlf`, `core.eol`, `text`/`eol`/legacy `crlf`, the indexed-CRLF
  check through the extracted `tracked_state::load_index_blob`) and runs no filter driver, plus the
  typed `SniffError::InvalidGitConfig`. In Tree Hugger, `package/checkout.rs` (`ChangedCheckout`,
  `StatusPolicy::{FileOnly, Symbols}`, the ownership walk moved from the CLI and the typed
  `ChangeRequestError`), `package/capture.rs` (`capture_changed_sources`, both sides per eligible
  path), `scanner.rs` (`SourceSelection` with `collect`/`admits_deleted` and the base commit's own
  ignore files) and `package/manifest.rs` (strict Cargo/Node loaders and the boundary classifier)
  were added. `SourceFile::from_historical_bytes` reads no disk. Work counters: `base_source_reads`,
  `base_inventory_walks`, `current_comparison_captures`.
- **Extract comparison facts.** `change/facts.rs` builds path-free `DeclarationFacts` (header, body,
  docs and text fingerprints, impl trait and context, parent, ranges) and file atoms;
  `Capability::Comparison` stores them as their own section (`SectionKind::Comparison`,
  `COMPARISON_REVISION`). A field's or variant's declaration span now covers the whole member
  (`EXTRACTOR_REVISION` 57), with goldens, a cache-upgrade row and a name-start listing tie-break.
- **Implement symbol comparison.** `change/matching.rs` pairs declarations per kind, qualified name
  and impl trait (equal header+body, then equal header, then source order), classifies them
  (signature, body, docs; formatting alone), finds rename hints and computes Histogram file hunks
  (`gix-imara-diff`). `change/compare.rs::compare_changes` preflights, captures, pairs exact moves,
  converts current bytes to their Git form (offsets mapped back with `CrMap`), analyzes both sides in
  parallel through the cache, and reports per-file changes, file-level ranges and per-side errors.
- **Select changed declarations.** `hug <declaration cmd> --changed[=BASE]` now selects only added
  or modified declarations (`cli/src/changed.rs::compare` → `cli/src/change_selection.rs`). The
  worker analyzes the retained compared bytes. JSON gains `changes_by_id`, JSONL `change`;
  `--json-full` rejects `--changed`; context parents are shown as `[in …]` lines and not counted
  (`classes` renders them the way `--tree` does). `--changed-files` is unchanged.
- **Departures from the plan** (also in `decisions_for_review`): the CLI keeps its `sniff`
  dependency for `grouping.rs` (handed to Phase 4); deleted-path package-boundary checks and the
  manifest loaders' production use wait for Phase 4's inventory; EOL treatment selects a comparison
  row through the converted bytes' content key, not an EOL field in section identity.
- **Pre-existing defects fixed while gating:** the L2 marker scoping (a typed line exactly as wide as
  the pane got the begin marker joined onto it by `capture-pane -J`; a blank line now precedes the
  marker), Sniff EOL fixtures inheriting Git for Windows' `core.autocrlf=true` (now pinned in
  `init_repo`), and a Windows-only unused import in `cli/tests/symbols/export_controls.rs`.

### Requirement → test mapping

| Requirement | Tests |
|---|---|
| EOL rules, no filter drivers, typed config errors | `sniff` `filesystem::git::eol_reader_tests::*` (22) |
| Capture: deleted paths, historical ignores, unreadable/unsupported sides, unrepresentable names, linked worktrees, nested repos, gitlinks, aliases, scanner parity | `tree-hugger` `l1::changed_capture::*` |
| Manifest loaders (Input Robustness Matrix cells) | `l1::manifest_loaders::*` (89 generated cells + guards) |
| Fingerprint invariants (doc attributes, cfg twins, same-trait impls, overloads, member punctuation/reordering, closures, raw literals, ASI, Python indentation, recovered errors) | `l1::comparison_facts::*` |
| Comparison section stored, narrowed, refused when damaged | `l1::cache_store::comparison_facts_are_their_own_section_…`, `…a_damaged_comparison_section_is_refused…` |
| Whole-member spans, shared spans, revision 57 upgrade | `l1::symbols_member_spans::*`, `cache_upgrade::entry_from_extractor_revision_fifty_six_…`, `order::equal_declaration_spans_list_in_written_order` |
| Matching order, classes, rename hints, file hunks | `change::matching::tests::*` (7), `change::compare::tests::*` (2) |
| Staged-but-restored bytes, add/remove/modify, rename hints, exact/edited/ambiguous moves, method-only edits, nested declarations, member additions/reordering, file-level imports, multiple classes, formatting-only, recovered parse failure, cached = uncached | `l1::change_compare::*` (13) |
| `--changed` selection, metadata, every report mode, `--json-full` rejection, file errors, moves, CRLF raw offsets, context parents | `cli` `changed::declarations::*` (10); bases and fatal Git cases loop both flags in `changed::bases` |
| Context parent rendering in a real terminal | `level2_declarations_in_{tmux,wezterm,kitty}::changed` |

### Verification (run by me, no sub-agents running)

- `tree-hugger/`: `just test` 6065 passed, none at or above 5 s (`target/slow-tests/current.md`:
  `slow: 0`); `just lint` clean; `just test-l2` 34 passed; `just check-tier-coverage tree-hugger`
  nothing stranded.
- `sniff/`: `just test` 3859 passed, 33 skipped, none slow; `just lint` clean.
- Dependents: nothing outside the area depends on `tree-hugger`. Sniff's change is additive (a new
  module, a new error variant, one extracted helper), so `cargo check --all-targets` over its 24
  reverse dependencies answered the question: all compile.
- `just cross-check --os windows`: `tree-hugger` 3290 passed; `tree-hugger-cli` 2749 passed (after
  the import fix); `sniff` failed one EOL test on the first run (inherited `core.autocrlf=true`), then
  2758 passed after one fix. The Windows rig again reports tests at or above 5 s (4 in the library,
  30–37 in the CLI, the process-spawning `changed::index_corruption` and `ownership` suites), all
  pre-existing and fewer than Phase 2's 60.
- Phase 3 complete: all four plan tasks are checked off and the gates are green. Implementation
  complete, ready for review.
