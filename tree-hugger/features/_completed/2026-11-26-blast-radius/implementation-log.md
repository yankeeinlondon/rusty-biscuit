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
  - |-
    Phase 4: dependents are searched only in files of the declaration's own language family (the same
    language, or JavaScript with TypeScript, C with C++, Bash with Zsh). The spec says the search uses
    every supported language across the scope but does not say a Python file can be a dependent of a
    Rust function. Matching across unrelated languages would list same-named Python or Go uses as
    name-only noise. Widening it is a one-line change in `package/references/mod.rs::related`; the
    listing threshold would then fill faster.
  - |-
    Phase 4: a dependent file that parsed only with recovery contributes no evidence at all and is
    listed under `coverage.limited_files`, even when the parse error sits in one region. The plan says
    such a file "limits that file instead of manufacturing evidence". The narrower alternative withholds
    only the regions marked `parse_error` and keeps the rest of the file's evidence; that changes one
    filter in `package_references` and the matching test.
  - |-
    Phase 4: an unreadable source inside the scope (not a compared file) is reported under
    `coverage.inaccessible` and does not change the exit code. File errors, which exit 1, stay reserved
    for the compared changed sources, as the plan's "strict file errors for compared source sides"
    reads. Treating an unreadable dependent file as an exit-1 error is the alternative; it would make
    one stray non-UTF-8 file fail every report of the package.
  - |-
    Phase 4: the name-only exclusions beyond the spec's list are conservative syntax rules: a call never
    names a module, namespace, interface or trait; an explicit uppercase `Type::` qualifier that is not
    the declaration's container excludes the use (a lowercase qualifier is a module path and is kept);
    a path segment that only qualifies a longer written path (`demo::parse` in `demo::parse::parse()`)
    is not a use of a function or variable; and in Rust, C and C++ a method-call form (`p.f()`,
    `p->f()`) cannot name a free function. Each is one predicate in `package/references/mod.rs`, so any
    can be dropped if a reviewer finds it too aggressive.
  - |-
    Phase 4: `--class` keeps only modified declarations with a matching class and omits additions,
    removals and file-level entries, except that `--class formatting` (with
    `--include formatting-changes`) also keeps a formatting-only file-level entry. The spec says only
    "select any matching class on a modified symbol". The alternative keeps additions and removals
    beside the class filter; that is one condition in `blast_radius::blast_radius`.
  - |-
    Phase 4: the text listing prints one change heading per entry (`Modified (signature, body)`, every
    class listed), the cross-file limit once below the scope line rather than per entry, and the member
    access limit as one dim line per changed method, field or property. Errors go to stderr in the
    listing (as for the declaration commands) and are last only in `--json`. JSON nests the per-change
    search facts under `coverage` (`dependents_searched`, `name_only_counts`, `name_only_listed`,
    `limits`). The spec fixes the field names but not this layout; changing it touches
    `cli/src/blast_radius.rs` and its tests only.
  - |-
    Phase 4: `--stats` package attribution still uses Sniff's repository package catalog, so `sniff`
    stays in `tree-hugger/cli/Cargo.toml`. Phase 3 handed over porting it onto the package inventory,
    but that inventory covers one package scope, while `--stats` groups a scan that spans many packages
    by Sniff's monorepo detection (names from every manifest kind, workspace members). Porting it would
    mean reimplementing that detection in Tree Hugger. The alternative is that port; it touches
    `cli/src/grouping.rs`, the package-stats docs and the grouping tests.
  - |-
    Phase 4: blast radius follows a renamed import (`use a::parse as p;`, `import { parse as p }`), so
    the `import_name` projection now stores the original name, not the alias, and
    `PROJECTION_REVISION` went from 1 to 2. Every stored file analysis is reported `Unknown` (and so
    analyzed for candidates) until it is rewritten. The alternative leaves the projection alone and
    reads aliases from the import section of every file, which loses the index's pruning.
  - |-
    Phase 5: a resolver's `Lookup::Missing` **excludes** the use when the search trusts the answer.
    This is intended to mean no supported route binds a package declaration. Review 4 found cases
    where the trust check still accepts an absence answer from a partial model. That is what lets
    `std::fs::read` or `other_crate::parse` drop out of a changed `read`/`parse`, and lets a deleted
    module make a use dangling. The alternative keeps every Missing as `name_only` with a new limit;
    that is one match arm in `search.rs::settle_lookup` and the expectations of the resolution suites.
  - |-
    Phase 5: in base mode (a removed declaration) the current file's own imports and written references
    come from the current source, and only its module position comes from the base package's inputs at
    the same path. A use in a file the base did not have is `module_not_in_tree`, never dangling. The
    alternative re-reads the use site from the base tree, which would miss uses added after the base.
  - |-
    Phase 5: Rust field uses come from the resolver's `member_sites` (package-only syntax facts) rather
    than new shared occurrence kinds, so the file-local occurrence reports, goldens and caches are
    unchanged. The cost is that `hug refs` lists a field use from another file only through the package
    search. Moving them into occurrences is a schema change across every report.
  - |-
    Phase 5: `hug refs` lists only proven rows from other files (`Resolved`); name-only package
    dependents are never shown there (they are in `hug blast-radius`). Another file's entry in `files`
    has empty `coverage`, and resolved owner names use the `file#qn` prefix like record names. The
    alternative shows name-only package suggestions too, which would bring back the guessing the
    boundary text rules out.
  - |-
    Phase 5: a manifest-less `hug refs` scope is the whole checkout (or the scan root outside Git), not
    the declaring file's directory, which `PackageScope::discover` would give; `refs::search_package`
    re-roots a Directory scope at the bound. A language without a package resolver skips the inventory
    and the search entirely (`files_searched: 0`, `cross_file_resolver_unavailable`).
  - |-
    Phase 5: `hug refs --verbose` keeps the selection's cache line exactly as before and prints the
    package search's work on its own `package search:` line (a `work_counters` delta). Folding the
    search into the existing line changed the pinned counts of 706 tests and would mix the library's
    cache lookups, which `CacheStats` does not see, with the CLI's.
  - |-
    Phase 5: a `--callees` row with a `resolved_target` drops its file-local explanation in text (`—
    Unresolved …`, `— Scoped to an import …`), since the arrow answers it; JSON keeps `absent_id`. The
    resolver also proves same-file targets the file-local lookup left name-only (`Shape.create` →
    `geometry.ts#Shape.create`).
  - |-
    Phase 5: the base-only path filter (`blast_radius::base_admits`) reads manifests and `.git` entries
    in the pinned base tree, closing Phase 4 open item 1; `count_base_inventory_walk` now has its caller
    in `PackageInventory::capture_base`, closing item 2.
  - |-
    Phase 5 (Rust agent): a `#[cfg]` declaration without a same-named twin counts as the one target;
    Before the Review 8 repair, direct paths outside the package, such as `std::`, `core::`, and
    `alloc::` paths, could return `Missing`. The named outside re-export cases now retain outside
    evidence. Before the Review 7 repair, the typed receiver reader also used the missing result to
    unwrap some same-named external types and could incorrectly prove a member of the enclosed
    type. The `Range as Box` field now stays limited. `pub(in path)` with an
    unresolvable path counts as visible; field visibility is not
    checked; Tree Hugger always makes a conventional `build.rs` its own crate root,
    even when Cargo disables it or selects a custom script; without `Cargo.toml` every Rust file is
    `module_not_in_tree`; an invalid manifest disables package-dependent Rust proof with a config limit.
    Review 5's repair still reads independently authored impl syntax under that limit. The plan named
    `TreeFile::extract_rust_import_metadata` for the keyword-glob fix; the query fix in `locals.scm`
    alone produced the full-path records, and
    `tree_file::rust_keyword_globs_keep_their_whole_module_path` covers six forms.
  - |-
    Phase 5 (ECMAScript agent): an unusable `tsconfig.json`/`jsconfig.json` limits only bare specifiers
    (relative proofs stand), so `DisabledResolver` is unused by this family; a JS importer reads
    `jsconfig.json` when present; a relative specifier matching no captured file is Missing (which makes
    a deleted file dangling, but a file whose analysis failed looks absent too); files tied in one probe
    step are `ambiguous_module_route` where TypeScript would pick by priority; `exports` targets are
    tried exactly or with the TS substitution only; `require` shadowing is file-wide; a destructured
    `require` is not followed (its names are local records that `search.rs` excludes before resolution).
  - |-
    Phase 5 (Python agent): the binding facts live in `package/references/python/facts.rs` rather than
    `analysis/scope/python.rs` as the plan suggested, so file-local Python occurrences (still
    `unsupported_language`) are untouched; `pyproject.toml` bounds the package but plays no part in
    resolution; `.pyi` stubs are not modules; a missing relative module is Missing; any
    `importlib`/`__import__`/`sys.path` use limits almost every lookup in the file; one `setattr` limits
    member proofs for every class of that file; an annotation naming an outside type limits rather than
    excludes.
  - |-
    Removed the `cross_file_resolver_unavailable` limit and the CLI's "import resolution covers four languages"
    line instead of keeping them for a future language. Once every language has a resolver, nothing can emit
    them, and the plan never said what to do with them. Keeping the variant would leave dead code and a
    documented JSON value that never appears. Restoring it is small: an `Option` return from
    `ResolverFamily::of`, the enum variant, and the CLI's early return.
  - |-
    C and C++ are one resolver family (`Native`, built in `c.rs` with C++ rules in `cpp.rs`), and so are
    Bash and Zsh (`Shell`, in `shell.rs` with the anchor forms in `bash.rs`/`zsh.rs`). The plan lists
    separate adapter files, but a C++ file includes C headers (a `.h` is always detected as C) and a Zsh
    script can source a Bash library. Separate families could not prove those routes. The cost is that a
    configuration limit for one disables both languages. Splitting them means two families and
    cross-family lookups in `search.rs`.
  - |-
    A use whose only visible binding is a header prototype (or `extern`) while the definition lives in
    another `.c` file is `unsupported_form`, whichever of the two records changed. The rule keeps
    "linking a prototype to a separate definition" limited. Binding the use to the prototype instead would
    prove it, but would silently drop dependents of an edited definition. The other option is to prove uses
    against the prototype and report definition edits as name-only. Only `c.rs` changes for either.
  - |-
    Java fields reached through a written receiver type are proven even when neither the class nor the
    field is `final`; only methods require `final`/`private`/`static` or a `final` class. Java binds field
    access statically, so this is sound, but it is looser than a literal reading of Rule 29 ("final classes
    or final member declarations"). In Java and C#, a class with any supertype limits every name it does not
    declare itself (`unmodeled_scope_rule`), and every method of such a type is `multiple_member_candidates`.
    That is strict and will limit much object-oriented code. Both rules live in `java/namespaces.rs`.
  - |-
    Perl treats a default import from a module outside the package (`use Carp;`) next to a proven import as
    an uncertain alternative, so the proven name becomes `outside_scope`. This follows "no uncertain
    alternative", but it hits most real files (`use Test::More;` in tests). The alternative is to assume
    outside modules export nothing that collides, at some risk of a wrong proof. The change is in `perl.rs`.
  - |-
    Shell ordering is textual: a function used in a body that appears above the `source` line, or above a
    later local definition, is not proven, even though it may resolve at run time. Modeling call-time order
    would need a call graph of the script. Lua treats a field write through any alias anywhere in the package
    as limiting that module's field everywhere. Both are conservative choices in `shell.rs`/`lua.rs`.
  - |-
    Go: an exported alias with re-export evidence (`type Key = geo.ID`) is followed to its target, so a
    seed on the alias declaration itself loses its direct uses. A `replace` directive limits only the routes
    it covers (`unsupported_config` on those uses) rather than disabling the resolver. `go.work` is not read
    (Tree Hugger never sees it as configuration). Scala: any `given`, `implicit` or `extension` in the
    package limits every member miss. Swift: stored properties of non-final classes are proven. All of these
    are local to the language module.
  - |-
    The language-support tables were written after the Wave 5 resolvers landed, from what each one
    actually implements, not published beforehand with "planned" markers. With no human gate between waves,
    publishing forms first and then reconciling them would only have added a drift step. Every doc example
    was checked against `hug blast-radius --json` output. Nothing needs redoing if this is accepted.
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
source_files_during_phase_4:
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/mod.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/cache/sections.rs
    - tree-hugger/lib/src/cache/store/mod.rs
    - tree-hugger/lib/src/cache/store/schema.rs
    - tree-hugger/lib/src/cache/symbol_cache.rs
    - tree-hugger/lib/src/lib.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/changed.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/changed/main.rs
    - tree-hugger/cli/tests/level2_declarations.rs
docs_updated_during_phase_4:
    - tree-hugger/README.md
    - tree-hugger/cli/README.md
    - tree-hugger/lib/README.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/cache-design/entry-format.md
docs_created_during_phase_4:
    - tree-hugger/docs/blast-radius.md
skills_files_updated_during_phase_4:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/cache.md
source_files_during_phase_5:
    - tree-hugger/lib/queries/vendor/rust/locals.scm
    - tree-hugger/lib/src/blast_radius/mod.rs
    - tree-hugger/lib/src/change/compare.rs
    - tree-hugger/lib/src/file/mod.rs
    - tree-hugger/lib/src/package/capture.rs
    - tree-hugger/lib/src/package/checkout.rs
    - tree-hugger/lib/src/package/references/config.rs
    - tree-hugger/lib/src/package/references/ecma.rs
    - tree-hugger/lib/src/package/references/ecma/facts.rs
    - tree-hugger/lib/src/package/references/ecma/specifier.rs
    - tree-hugger/lib/src/package/references/ecma/tsconfig.rs
    - tree-hugger/lib/src/package/references/inventory.rs
    - tree-hugger/lib/src/package/references/mod.rs
    - tree-hugger/lib/src/package/references/python.rs
    - tree-hugger/lib/src/package/references/python/facts.rs
    - tree-hugger/lib/src/package/references/resolver.rs
    - tree-hugger/lib/src/package/references/rust.rs
    - tree-hugger/lib/src/package/references/rust/crates.rs
    - tree-hugger/lib/src/package/references/rust/facts.rs
    - tree-hugger/lib/src/package/references/rust/lookup.rs
    - tree-hugger/lib/src/package/references/rust/members.rs
    - tree-hugger/lib/src/package/references/search.rs
    - tree-hugger/lib/tests/l1/blast_depth.rs
    - tree-hugger/lib/tests/l1/blast_radius.rs
    - tree-hugger/lib/tests/l1/main.rs
    - tree-hugger/lib/tests/l1/resolution_ecma.rs
    - tree-hugger/lib/tests/l1/resolution_python.rs
    - tree-hugger/lib/tests/l1/resolution_rust.rs
    - tree-hugger/lib/tests/l1/resolution_support.rs
    - tree-hugger/lib/tests/l1/tree_file.rs
    - tree-hugger/lib/tests/l1/tsconfig_loader.rs
    - tree-hugger/cli/src/blast_radius.rs
    - tree-hugger/cli/src/main.rs
    - tree-hugger/cli/src/refs.rs
    - tree-hugger/cli/src/scan.rs
    - tree-hugger/cli/tests/changed/blast_radius.rs
    - tree-hugger/cli/tests/level2_declarations.rs
    - tree-hugger/cli/tests/symbols/cache_upgrade.rs
    - tree-hugger/cli/tests/symbols/refs.rs
    - tree-hugger/cli/tests/fixtures/golden/symbols.json
    - tree-hugger/cli/tests/fixtures/golden/symbols.jsonl
docs_updated_during_phase_5:
    - docs/dependencies.md
    - tree-hugger/docs/blast-radius.md
    - tree-hugger/docs/cli.md
    - tree-hugger/docs/dependencies.md
    - tree-hugger/docs/library.md
    - tree-hugger/docs/overview.md
    - tree-hugger/docs/references.md
    - tree-hugger/docs/references/hug-refs.md
    - tree-hugger/docs/references/language-support.md
    - tree-hugger/docs/release-notes.md
    - tree-hugger/lib/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
    - .claude/skills/tree-hugger/SKILL.md
    - .claude/skills/tree-hugger/api-reference.md
    - .claude/skills/tree-hugger/cli-architecture.md
    - .claude/skills/tree-hugger/extraction.md
source_files_during_phase_6:
  - sniff/lib/src/filesystem/repo/go.rs
  - tree-hugger/cli/src/blast_radius.rs
  - tree-hugger/cli/src/refs.rs
  - tree-hugger/cli/tests/changed/blast_radius.rs
  - tree-hugger/cli/tests/level2_declarations.rs
  - tree-hugger/cli/tests/symbols/refs.rs
  - tree-hugger/lib/src/package/references/config.rs
  - tree-hugger/lib/src/package/references/mod.rs
  - tree-hugger/lib/src/package/references/resolver.rs
  - tree-hugger/lib/src/package/references/search.rs
  - tree-hugger/lib/src/package/references/bash.rs
  - tree-hugger/lib/src/package/references/c.rs
  - tree-hugger/lib/src/package/references/c/facts.rs
  - tree-hugger/lib/src/package/references/cpp.rs
  - tree-hugger/lib/src/package/references/csharp.rs
  - tree-hugger/lib/src/package/references/csharp/facts.rs
  - tree-hugger/lib/src/package/references/go.rs
  - tree-hugger/lib/src/package/references/go/facts.rs
  - tree-hugger/lib/src/package/references/java.rs
  - tree-hugger/lib/src/package/references/java/facts.rs
  - tree-hugger/lib/src/package/references/java/namespaces.rs
  - tree-hugger/lib/src/package/references/lua.rs
  - tree-hugger/lib/src/package/references/lua/facts.rs
  - tree-hugger/lib/src/package/references/perl.rs
  - tree-hugger/lib/src/package/references/perl/facts.rs
  - tree-hugger/lib/src/package/references/php.rs
  - tree-hugger/lib/src/package/references/php/facts.rs
  - tree-hugger/lib/src/package/references/scala.rs
  - tree-hugger/lib/src/package/references/scala/facts.rs
  - tree-hugger/lib/src/package/references/shell.rs
  - tree-hugger/lib/src/package/references/shell/facts.rs
  - tree-hugger/lib/src/package/references/swift.rs
  - tree-hugger/lib/src/package/references/swift/facts.rs
  - tree-hugger/lib/src/package/references/zsh.rs
  - tree-hugger/lib/tests/l1/main.rs
  - tree-hugger/lib/tests/l1/resolution_support.rs
  - tree-hugger/lib/tests/l1/resolution_c.rs
  - tree-hugger/lib/tests/l1/resolution_cpp.rs
  - tree-hugger/lib/tests/l1/resolution_csharp.rs
  - tree-hugger/lib/tests/l1/resolution_go.rs
  - tree-hugger/lib/tests/l1/resolution_java.rs
  - tree-hugger/lib/tests/l1/resolution_lua.rs
  - tree-hugger/lib/tests/l1/resolution_perl.rs
  - tree-hugger/lib/tests/l1/resolution_php.rs
  - tree-hugger/lib/tests/l1/resolution_scala.rs
  - tree-hugger/lib/tests/l1/resolution_shell.rs
  - tree-hugger/lib/tests/l1/resolution_swift.rs
docs_updated_during_phase_6:
  - sniff/docs/sniff-library-architecture.md
  - tree-hugger/docs/blast-radius.md
  - tree-hugger/docs/cli.md
  - tree-hugger/docs/overview.md
  - tree-hugger/docs/references.md
  - tree-hugger/docs/references/hug-refs.md
  - tree-hugger/docs/references/language-support.md
  - tree-hugger/docs/release-notes.md
  - tree-hugger/lib/README.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
  - .claude/skills/sniff/SKILL.md
  - .claude/skills/tree-hugger/api-reference.md
  - .claude/skills/tree-hugger/cli-architecture.md
source_code:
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
  - Cargo.lock
  - tree-hugger/cli/src/scan.rs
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
  - sniff/lib/src/filesystem/git/tracked_state.rs
  - sniff/lib/src/filesystem/git/eol_reader.rs
  - sniff/lib/src/filesystem/git/eol_reader_tests.rs
  - tree-hugger/lib/src/lib.rs
  - tree-hugger/lib/src/change/mod.rs
  - tree-hugger/lib/src/change/facts.rs
  - tree-hugger/lib/src/change/matching.rs
  - tree-hugger/lib/src/change/compare.rs
  - tree-hugger/lib/src/cache/storage/comparison.rs
  - tree-hugger/lib/src/analysis/coverage.rs
  - tree-hugger/lib/src/analysis/counters.rs
  - tree-hugger/lib/src/shared/schema_v2/mod.rs
  - tree-hugger/lib/src/file/tree_file.rs
  - tree-hugger/lib/src/file/extract/doc_comments.rs
  - tree-hugger/lib/src/package/mod.rs
  - tree-hugger/lib/src/package/checkout.rs
  - tree-hugger/lib/src/package/capture.rs
  - tree-hugger/lib/src/package/manifest.rs
  - tree-hugger/lib/src/package/tree_package.rs
  - tree-hugger/lib/src/scanner.rs
  - tree-hugger/lib/tests/l1/change_compare.rs
  - tree-hugger/lib/tests/l1/changed_capture.rs
  - tree-hugger/lib/tests/l1/manifest_loaders.rs
  - tree-hugger/lib/tests/l1/comparison_facts.rs
  - tree-hugger/lib/tests/l1/symbols_member_spans.rs
  - tree-hugger/lib/tests/l1/symbols_query.rs
  - tree-hugger/cli/Cargo.toml
  - tree-hugger/cli/src/change_selection.rs
  - tree-hugger/cli/src/declarations.rs
  - tree-hugger/cli/src/declarations_grouping_tests.rs
  - tree-hugger/cli/src/classes.rs
  - tree-hugger/cli/src/render.rs
  - tree-hugger/cli/src/report.rs
  - tree-hugger/cli/src/order.rs
  - tree-hugger/cli/tests/changed/declarations.rs
  - tree-hugger/cli/tests/support/terminal_report.rs
  - tree-hugger/cli/tests/symbols/terminal_scope.rs
  - tree-hugger/cli/tests/symbols/export_controls.rs
  - tree-hugger/cli/tests/symbols/order.rs
  - tree-hugger/cli/tests/symbols/reports.rs
  - tree-hugger/cli/tests/symbols/export_prose_markdown.rs
  - tree-hugger/cli/tests/fixtures/golden/symbols.plain
  - tree-hugger/cli/tests/fixtures/golden/symbols.markdown
  - tree-hugger/cli/tests/fixtures/golden/symbols.prose
  - tree-hugger/cli/tests/fixtures/golden/symbols.tree
  - tree-hugger/cli/tests/fixtures/golden/symbols.tsv
  - tree-hugger/cli/tests/fixtures/golden/symbols-signatures-full.plain
  - tree-hugger/lib/src/blast_radius/mod.rs
  - tree-hugger/lib/src/package/references/mod.rs
  - tree-hugger/lib/src/package/references/inventory.rs
  - tree-hugger/lib/tests/l1/blast_radius.rs
  - tree-hugger/cli/src/blast_radius.rs
  - tree-hugger/cli/tests/changed/blast_radius.rs
  - tree-hugger/lib/queries/vendor/rust/locals.scm
  - tree-hugger/lib/src/package/references/config.rs
  - tree-hugger/lib/src/package/references/ecma.rs
  - tree-hugger/lib/src/package/references/ecma/facts.rs
  - tree-hugger/lib/src/package/references/ecma/specifier.rs
  - tree-hugger/lib/src/package/references/ecma/tsconfig.rs
  - tree-hugger/lib/src/package/references/python.rs
  - tree-hugger/lib/src/package/references/python/facts.rs
  - tree-hugger/lib/src/package/references/resolver.rs
  - tree-hugger/lib/src/package/references/rust.rs
  - tree-hugger/lib/src/package/references/rust/crates.rs
  - tree-hugger/lib/src/package/references/rust/facts.rs
  - tree-hugger/lib/src/package/references/rust/lookup.rs
  - tree-hugger/lib/src/package/references/rust/members.rs
  - tree-hugger/lib/src/package/references/search.rs
  - tree-hugger/lib/tests/l1/blast_depth.rs
  - tree-hugger/lib/tests/l1/resolution_ecma.rs
  - tree-hugger/lib/tests/l1/resolution_python.rs
  - tree-hugger/lib/tests/l1/resolution_rust.rs
  - tree-hugger/lib/tests/l1/resolution_support.rs
  - tree-hugger/lib/tests/l1/tree_file.rs
  - tree-hugger/lib/tests/l1/tsconfig_loader.rs
  - tree-hugger/cli/src/refs.rs
  - sniff/lib/src/filesystem/repo/go.rs
  - tree-hugger/lib/src/package/references/bash.rs
  - tree-hugger/lib/src/package/references/c.rs
  - tree-hugger/lib/src/package/references/c/facts.rs
  - tree-hugger/lib/src/package/references/cpp.rs
  - tree-hugger/lib/src/package/references/csharp.rs
  - tree-hugger/lib/src/package/references/csharp/facts.rs
  - tree-hugger/lib/src/package/references/go.rs
  - tree-hugger/lib/src/package/references/go/facts.rs
  - tree-hugger/lib/src/package/references/java.rs
  - tree-hugger/lib/src/package/references/java/facts.rs
  - tree-hugger/lib/src/package/references/java/namespaces.rs
  - tree-hugger/lib/src/package/references/lua.rs
  - tree-hugger/lib/src/package/references/lua/facts.rs
  - tree-hugger/lib/src/package/references/perl.rs
  - tree-hugger/lib/src/package/references/perl/facts.rs
  - tree-hugger/lib/src/package/references/php.rs
  - tree-hugger/lib/src/package/references/php/facts.rs
  - tree-hugger/lib/src/package/references/scala.rs
  - tree-hugger/lib/src/package/references/scala/facts.rs
  - tree-hugger/lib/src/package/references/shell.rs
  - tree-hugger/lib/src/package/references/shell/facts.rs
  - tree-hugger/lib/src/package/references/swift.rs
  - tree-hugger/lib/src/package/references/swift/facts.rs
  - tree-hugger/lib/src/package/references/zsh.rs
  - tree-hugger/lib/tests/l1/resolution_c.rs
  - tree-hugger/lib/tests/l1/resolution_cpp.rs
  - tree-hugger/lib/tests/l1/resolution_csharp.rs
  - tree-hugger/lib/tests/l1/resolution_go.rs
  - tree-hugger/lib/tests/l1/resolution_java.rs
  - tree-hugger/lib/tests/l1/resolution_lua.rs
  - tree-hugger/lib/tests/l1/resolution_perl.rs
  - tree-hugger/lib/tests/l1/resolution_php.rs
  - tree-hugger/lib/tests/l1/resolution_scala.rs
  - tree-hugger/lib/tests/l1/resolution_shell.rs
  - tree-hugger/lib/tests/l1/resolution_swift.rs
documentation:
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
  - docs/dependencies.md
  - tree-hugger/docs/cache-design.md
  - tree-hugger/docs/cache-design/lookup.md
  - tree-hugger/docs/cache-design/robustness.md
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
  - tree-hugger/docs/symbol-reports/json-reports.md
  - tree-hugger/docs/symbol-reports/selectors.md
  - tree-hugger/lib/README.md
  - tree-hugger/docs/release-notes.md
  - tree-hugger/docs/symbol-records/fields.md
  - tree-hugger/docs/blast-radius.md
  - tree-hugger/docs/references/language-support.md
completed_phase: 6
implemented: true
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
- Phase 3 complete: all four plan tasks are checked off and the local gates are green. The
  Windows timing gate remains open for the recorded slow cases.

## Phase 4

- Started Phase 4 (blast-radius command and direct evidence). Worked serially in the main session:
  the library pieces are tightly coupled (`blast_radius` sequences comparison, seed selection and the
  package search), so splitting them across sub-agents would have cost more coordination than it saved.
- **Index package evidence** (library): `package/references/inventory.rs` (`PackageScope::discover`
  through the strict manifest loaders, which now have their first production caller;
  `PackageInventory::capture` walks the scope once with the scanner's normal rules, every language,
  tests included, skips directories holding any manifest or `.git` entry below the scope root, and
  reuses captured current bytes for files retained in the comparison result) and `package/references/mod.rs`
  (`package_references`). Candidate files come from the store's use-name and import projections
  (`SymbolCache::indexed_name_matches`, new `Store::lookup_imported_names`); a file the store cannot
  answer for is analyzed with occurrences (which fills the projections), and with the cache disabled
  every file is analyzed and judged by the same used-or-imported-name rule, so cold, warm, disabled
  and fallback runs agree.
- **Direct evidence rules** (`package/references/mod.rs`): `established` is a same-file `Scoped`
  occurrence or an `extends`/`implements` relation whose target ID is the declaration's current ID;
  everything else that survives the exclusions is `name_only` (no `resolved` producer exists until the
  Phase 5 resolvers, and every searched seed says so with `cross_file_resolver_unavailable`; methods,
  fields and properties add `member_access_unresolved`). Relations are collected before occurrences
  so the site keeps its declaring owner; a relation without its own span borrows the same-named
  occurrence in the declaration header. Locals roll up to the innermost item or member; ownerless
  regions keep their span. Import aliases (`use a::parse as p`) are followed. Name-only evidence is
  counted as distinct sites and files and listed at five files or fewer (or on request).
- **Render blast reports** (`cli/src/blast_radius.rs`): listing through `Renderer`/`Prose`/
  `UnorderedList` (links, wrapping and `--plain` as for `refs`), `--json` envelope with
  `report_schema_version` 1 and `errors` last, `--jsonl` lines carrying versions/root/base/scope,
  `--count`. Paths are checkout-relative; the commit is abbreviated to 7 characters in text only.
- **Wire blast command**: `lib/src/blast_radius/mod.rs::blast_radius` decides the scope through the
  strict manifest loaders (new `ChangeRequestError::Scope`), compares with the scope root as the
  selection root, drops changes in nested packages, selects seeds by re-running the request's
  `SymbolQuery` over the retained compared bytes of each side (`FileComparison::base_source` is new,
  beside `current_source`), and captures the package only when a non-formatting symbol change was
  selected and the search is not skipped. `Command::BlastRadius` in `cli/src/main.rs` validates
  arguments before discovery (exit 2) and reuses `classify_filters`, `resolve_file_selectors`,
  `Selection` and `Declarations::Symbols.query`; `ChangedFlag::BlastBase` words its Git failures.
- **Pre-existing behavior seen, not changed:** WezTerm and Kitty are not installed on this host, so
  their L2 registrations return early (as in Phase 3); tmux ran every scenario.

### Late fix: renamed imports

Documentation review found that a renamed import (`use crate::parse::parse as p;`) was not followed:
an import record's `name` is the local alias, and the original name lives only in
`symbol.qualified_name`. `package::references::imported_name` now returns the original name; the
`import_name` projection stores it (`PROJECTION_REVISION` 1 → 2), and the search treats the alias's
uses as `name_only` evidence. Test: `an_aliased_import_is_followed_to_its_uses`. The blast-radius
write-failure message was aligned with the documented `error: cannot write output: …`.

### Requirement → test mapping

| Requirement | Test (L1 unless noted) |
| --- | --- |
| Same-file callers are `established`; test callers elsewhere in the package are found | `lib/tests/l1/blast_radius.rs::a_selected_seed_sees_same_file_callers_and_test_callers_across_the_package` |
| Scope stops at nested packages and independent checkouts | `nested_packages_and_independent_checkouts_are_outside_the_scope` |
| Shadowing, explicit qualifiers and call kinds exclude same-named uses | `shadowing_bindings_explicit_qualifiers_and_call_kinds_exclude_a_same_named_use`, `a_trait_is_never_the_target_of_a_call` |
| A relation and an occurrence at one site count once | `a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence` |
| Ownerless uses keep their region | `a_use_without_a_declaration_owner_keeps_its_region` |
| Name-only listing threshold (≤5 files listed, otherwise counted) | `name_only_dependents_in_five_files_are_listed_and_in_six_only_counted` |
| Member-access limit for methods, fields and properties | `a_changed_method_reports_the_member_access_limit_even_with_no_dependents` |
| Removed declarations are searched by name | `a_removed_declaration_is_searched_by_name_in_the_current_package` |
| Recovered parses contribute no evidence and are listed as limited | `a_dependent_that_parses_only_with_recovery_contributes_no_evidence` |
| An unreadable file is coverage, not a failure | `an_unreadable_source_in_the_scope_is_inaccessible_not_fatal` |
| `--change`, `--class` and declaration selectors narrow entries; base-side selection | `change_and_class_filters_and_declaration_selectors_narrow_the_entries`, `a_removal_is_selected_by_its_base_side`; CLI `base_side_file_and_kind_filters_select_a_removal` |
| `--no-dependents` and formatting-only selections capture no package | `skipped_and_formatting_only_selections_capture_no_package`; CLI `formatting_entries_are_listed_without_dependents` |
| Directory scope without a manifest; malformed manifest fails first | `a_directory_without_a_manifest_is_a_directory_scope`, `a_malformed_manifest_fails_the_request_before_any_comparison`; CLI `a_malformed_package_manifest_is_a_located_request_failure` |
| Warm cache reflects edited, new, deleted and renamed callers | `every_run_reads_the_current_callers_on_a_warm_cache` |
| Uncached, cold, warm and fallback agree; a warm run constructs no parser | `uncached_cold_warm_and_fallback_runs_agree`; CLI `reports_are_identical_across_workers_and_cache_states` |
| Renamed imports are followed | `an_aliased_import_is_followed_to_its_uses` |
| Listing shows base, scope, tiers, evidence and a summary | CLI `cli/tests/changed/blast_radius.rs::the_listing_shows_the_base_scope_tiers_evidence_and_a_summary` |
| JSON envelope: versions, full IDs, both sides, errors last | CLI `json_carries_versions_full_ids_both_sides_and_errors_last` |
| `--count`; empty comparison in every mode | CLI `count_counts_symbol_and_file_level_entries`, `an_empty_comparison_is_reported_in_every_mode` |
| A file error keeps the other changes and exits 1; a Git failure writes no stdout | CLI `a_source_error_keeps_the_other_changes_and_exits_one`, `a_git_failure_writes_nothing_to_stdout` |
| Invalid argument combinations exit 2 before discovery | CLI `argument_errors_exit_two_before_discovery` |
| Styled listing in a real terminal | L2 `cli/tests/level2_declarations.rs::check_blast_radius` (tmux; WezTerm/Kitty unavailable on this host) |

### Verification

Run from `tree-hugger/` with no subagent running, after the last change:

- `just test`: 6095 passed, none at or above 5 s.
- `just lint`: clean for `tree-hugger` and `tree-hugger-cli`.
- `just test-l2`: 37 passed (WezTerm and Kitty are not installed here; their cases return early).
- `just check-tier-coverage tree-hugger`: no stranded tiers.
- `just cross-check tree-hugger --os windows`: 3309 passed. `just cross-check tree-hugger-cli --os windows`:
  2760 passed. Both ran a patched tree, so neither published an observation. The Windows tests at or
  above 5 s are all pre-existing (`symbols_cache_lexical::lexical_inventory_{js,ts}`,
  `symbols_cache_imports::stored_imports_*`, and the CLI's Git-heavy `index_corruption`/`ownership`
  suites). The same tests were slow at earlier commits on that host; none is a blast-radius test.
- Dependents: no package outside the area depends on `tree-hugger`.

## Phase 5

- Started Phase 5 (first-pass resolution). Phase 4's changes were still uncommitted in the working tree
  when this phase began, so `git status` mixes Phase 4 and Phase 5 files; the Phase 5 frontmatter lists
  only the files this phase created or edited.
- **Resolver contract** (main session): `package/references/resolver.rs` (`PackageResolver`, `Lookup`
  = `Unique { target, route }` / `Missing` / `Limited(ResolutionLimit)`, `UseSite`, `MemberSite`,
  `ResolverFamily`), `package/references/config.rs` (`PackageConfig` captured once per side,
  `ConfigLimit`), `package/references/search.rs` (the evidence rules moved out of `mod.rs`, now
  consulting the resolver for every site the file-local lookup leaves name-only), breadth-first
  `--depth` in `mod.rs::deepen`, and the base-package inventory
  (`PackageInventory::capture_base`, over the comparison's still-open `BaseTree`).
- **Resolvers** (three foreground-scoped subagents, one per family, each owning only its own files):
  - Rust (`rust.rs`, `rust/{facts,crates,lookup,members}.rs`): Cargo target roots, module trees,
    imports/re-exports/globs (cyclic and keyword globs), written paths including macro tokens, and nominal
    members through written types, declared field chains, and impl members in other files. Review 5 found
    that generic names can be mistaken for nominal types and that some empty impls lose relation evidence.
    Review 7 reproduced wrong member proofs when a local is outside its scope or a pointer-like receiver
    supplies the member itself.
    The keyword-glob
    record fix is in `lib/queries/vendor/rust/locals.scm`; `EXTRACTOR_REVISION` 57 → 58 with
    `cache_upgrade::entry_from_extractor_revision_fifty_seven_is_not_served_after_keyword_glob_imports_are_recorded`
    and the golden version strings. 32 `resolution_rust` tests.
  - ECMAScript (`ecma.rs`, `ecma/{facts,specifier,tsconfig}.rs`): ESM, literal CommonJS, probing,
    `paths`/`baseUrl`, self-name `exports` conditions, barrels, members through written types, `this`.
    23 `resolution_ecma` tests, 3 unit tests, 5 `tsconfig_loader` tests.
  - Python (`python.rs`, `python/facts.rs`): relative/absolute/`src` layout imports, package-root
    qualification, literal `__all__`, `__init__.py` forwarding, scopes and shadowing, members through
    annotations and `self`/`cls`, class bases. 17 `resolution_python` tests.
- Integration fixes found by the agents (in `search.rs`): an aliased use the file-local lookup leaves
  unbound (`P()` after `from .math import Point as P`) now reaches the resolver and counts only when
  proven. The tested Python module-qualified base, `class C(math.Point)`, is located at `Point`.
  Review 4 found that a same-named qualifier can receive the relation instead. Tests: `resolution_python_aliases_and_shadowing`,
  `resolution_python_class_bases_resolve`.
- Phase 4 expectations updated for the new tiers: `blast_radius::a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence`
  and `a_use_without_a_declaration_owner_keeps_its_region` (TypeScript sites now `Resolved`), and the
  two Rust ones the Rust agent changed (no `cross_file_resolver_unavailable`).
- **Depth**: `blast_depth::{the_base_package_is_read_only_for_a_searched_removal,
  depth_follows_proven_edges_breadth_first, depth_tiers_are_the_weakest_edge_on_the_path,
  depth_prefers_the_shortest_path_then_the_strongest_tier}` cover base-work absence (no removal,
  filtered-out removal, skipped search), cycles, a recursive root, the bottleneck tier, two equally
  short paths, a longer stronger path, each site once, an ownerless endpoint and name-only evidence
  that is never followed. CLI: `resolved_dangling_and_deeper_dependents_are_listed_and_in_json`
  (listing, `--depth 2`, JSON `dangling`/`distance`/`route`) and
  `an_unusable_tsconfig_is_a_located_config_limit`; argument errors for `--depth` in
  `argument_errors_exit_two_before_discovery`.
- **refs v2**: `refs::{a_cross_file_call_is_listed_only_when_its_import_proves_it,
  the_package_searched_is_the_declarations_not_the_scans, callees_carry_the_package_declaration_they_resolve_to,
  a_language_without_a_resolver_searches_no_other_file}`, plus the updated envelope/version, boundary
  and multi-file cost tests (`a_multi_file_scan_analyzes_evidence_only_in_the_declaring_file` now pins
  the `package search:` line). Fixed while testing: a manifest-less scope was the declaring file's
  directory (now the checkout or scan root); a language without a resolver captured an inventory for
  nothing (now skipped); the refs `scope` object now shares `blast_radius::ScopeMeta`
  (`{kind, name, path}`, `.` for the root) instead of a second shape with `root: ""`.
- **L2** (`cli/tests/level2_declarations.rs`, all registered backends; tmux ran here, focus-safe):
  `check_refs` adds the scope line, the bold Resolved group and owner, dim linked locations in another
  file, the dim `→` before a package target and a dim `— Unresolved` explanation; `check_blast_radius`
  adds the `resolved` tier, the italic `dangling` marker and the dim `(2 steps)` distance.
- **Requirement → test map** (Rules 20–26):
  - resolver contract, proof states, limits with reasons: `resolution_*` suites, `tsconfig_loader`.
  - Rule 21 dangling: `resolution_{rust,ecma,python}_*` removed symbol / deleted file / edited move /
    removed re-export / surviving replacement / new module, `blast_depth::the_base_package_is_read_only_for_a_searched_removal`,
    CLI `resolved_dangling_and_deeper_dependents_are_listed_and_in_json`.
  - Rule 22 refs: the four `refs::` tests above and `check_refs`.
  - `--depth`: the four `blast_depth` tests and the CLI listing test.
  - config limits: `tsconfig_loader`, `resolution_ecma_invalid_tsconfig_keeps_relative_proofs`, CLI
    `an_unusable_tsconfig_is_a_located_config_limit`.
- **Docs**: `docs/references/language-support.md` gained "Package resolution" (per-language proven
  and limited forms) and "Resolution limits"; `references.md`, `references/hug-refs.md` (package
  boundary, v2 JSON, the `package search:` line), `blast-radius.md` (examples checked against real
  output: `other::parse` is now excluded in Rust, the tsconfig limit text and pointer), `cli.md`,
  `library.md`, `overview.md`, `release-notes.md`, the dependency notes and `lib/README.md`.
  `coverage.md`, `name-lookup.md` and `invocation-forms.md` were reviewed: they describe file-local
  occurrences only and stay correct.
- **Gates** (no subagent running): `just lint` clean; `just test` 6187 passed, none at or above 5 s;
  `just test-l2` 37 passed; `just check-tier-coverage tree-hugger` nothing stranded.
  `affected_scope.py` over the working tree selects `tree-hugger`, `tree-hugger-cli`, a narrowed
  `darkmatter` L1 cell (two `shipped_schema_corpus` tests read the skill files: 2 passed) and a
  `test-toolkit` lint cell (`just archive-path-guard`: 2 passed); no reverse dependencies.
- **Windows** (`just cross-check <pkg> --os windows`, first attempt): `tree-hugger` 3394 passed;
  `tree-hugger-cli` 2766 passed, 37 skipped. Slow there: four `symbols_cache_*` lib tests and the
  `index_corruption`/`ownership`/`reports` CLI cases, all recorded slow on that host before this
  phase; new is `refs::outgoing_import_and_local_provenance_keeps_cold_warm_reports_distinct` at 5.0 s
  (37 `hug` runs; 1.4 s on Linux). The package-run log does not establish the Windows host load
  needed for the 10 s allowance. `os_failing` was not set.

Phase 5 complete: all six tasks are checked off and the local gates are green. The Windows timing
gate remains open for the recorded slow cases.

## Phase 6

### Approach

- **Scaffolding first (orchestrator).** Registered every remaining language in
  `resolver.rs` (`ResolverFamily::{Go, Swift, Scala, Native (C + C++), Java, CSharp, Php, Perl, Lua,
  Shell (Bash + Zsh)}`) with placeholder modules, declared the eleven `resolution_<family>` test
  modules in `lib/tests/l1/main.rs`, added `go.mod` and `Package.swift` to `config::CONFIG_FILES`, and
  gave the shared harness (`resolution_support.rs`) a `seed_limits` helper so every suite can assert
  both proofs and limits. That kept the four Wave 5 tasks on disjoint files.
- **Wave 5 (four foreground subagents in parallel, scoped verification only).** Compiled modules
  (Go/Swift/Scala + Sniff's `parse_go_mod`), native includes (C/C++), managed namespaces
  (Java/C#/PHP, sharing `java/namespaces.rs`), script imports (Perl/Lua/Bash/Zsh, shell facts shared
  in `shell/facts.rs`). No query or extraction file changed, so no `EXTRACTOR_REVISION` bump
  (still 58) and no cache-upgrade row was needed.
- **Integration (orchestrator).**
  - `ResolverFamily::of` is now total. `DependentLimit::CrossFileResolverUnavailable` could no longer
    be emitted, so it was removed with the CLI's `refs::resolves` early return and the listing's
    "Import resolution covers Rust, TypeScript, JavaScript and Python" line. The `hug refs` boundary
    text (`BOUNDARY`, its L2 golden, and the three doc copies) now reads "… by its language's
    import, include and path rules."
  - Shared search fixes from the subagents' reports (`search.rs`):
    - `owner_at` contains a site by declaration **and** body span (`extent`), because a C/C++ function
      record's declaration span is only its declarator. Member evidence in C/C++ bodies used to be
      ownerless (`c_member_evidence_is_owned_by_its_function`).
    - A qualified base (`geo::Shape`, `App\Shape`, `math.Point`) is looked up by its last segment in
      every language (it was Python only). A C++ `class Square : public geo::Shape` is now `Extends`
      evidence instead of a `Usage` (`cpp_written_base_class_is_resolved` updated).
    - `qualifier_excludes` compares against the container's last segment, so a Perl container
      `Foo::Bar` is not mistaken for another type.
  - Not changed: `imported_name` still does not split PHP `\` paths. The PHP resolver's
    `exposed_names` already finds `use … as` aliases, and changing it would alter the stored
    import projection (a revision bump) for no behavior gain.
  - Known remaining gaps, documented in `language-support.md`:
    - a header with the `extern "C"` `#ifdef __cplusplus` wrapper fails to parse as C, so its
      declarations are not reported as changes;
    - `qualifier_excludes` still drops a limited PHP `Alias::m()` after `class_alias`;
    - `require $module;` is a tree-sitter-perl parse error, so that file is a limited file.
- **CLI wiring against the shipped binary.**
  - `changed::blast_radius::go_resolved_and_limited_dependents_agree_with_refs`: Go import proven
    (`resolved`, route `import`) and an outside-module import kept `name_only` with `outside_scope`,
    in the listing and JSON; `hug refs` on the same repository lists only the proven use.
  - `symbols::refs::second_pass_languages_prove_uses_in_other_files` (replaces
    `a_language_without_a_resolver_searches_no_other_file`): Go without `go.mod` (same directory
    proven, another directory not) and C through a quoted include; `--callers` text.
  - `refs::constructed_types_and_implicit_members_are_callees_and_callers` now accepts a proven
    `→` target and asserts `Call C 4:13 → construct.java#C`: the Java resolver proves a
    same-file constructed class.
- **Docs.**
  - `docs/references/language-support.md` "Package resolution": a section for every new
    language with a proven/limited code example and Proven/Limit tables. The examples were checked
    against `hug blast-radius --json` in scratch repositories; the C and Java examples were
    corrected from that output.
  - `blast-radius.md`: resolver coverage, the limits table without `cross_file_resolver_unavailable`,
    and the qualifier paragraph.
  - `cli.md`: a Java method with limited receiver proof (real listing) and the detached-HEAD
    `--base upstream` error.
  - Also updated: `references.md`, `references/hug-refs.md` (manifests, JSON coverage),
    `overview.md`, `release-notes.md`, `lib/README.md`, Sniff's architecture doc (`parse_go_mod`),
    and the `sniff` and `tree-hugger` skills.
  - `docs/dependencies.md` is unchanged: no crate was added.
- **Requirement → test map.**
  - Rule 29 proof families and limit cells, per language, all in `lib/tests/l1/`:
    `resolution_go` (12), `resolution_swift` (9), `resolution_scala` (8), `resolution_c` (12),
    `resolution_cpp` (10), `resolution_java` (11), `resolution_csharp` (11), `resolution_php` (9),
    `resolution_perl` (11), `resolution_lua` (12), `resolution_shell` (16 Bash/Zsh). Each covers its
    row's positive forms with route assertions, shadowing or exclusion, every limit family, and a
    removal that is `Resolved dangling`.
  - Unit tests: `bash::tests::only_the_quoted_exact_form_anchors` and
    `zsh::tests::the_script_directory_anchor_takes_a_literal_suffix`.
  - Go `go.mod` robustness row:
    - Sniff unit tests `go_mod_{control_names_the_module, missing_directive_is_rejected,
      empty_path_is_rejected, quoted_path_is_decoded, inline_comment_is_ignored,
      duplicate_directive_is_rejected, trailing_noncomment_is_rejected, malformed_documents_are_located,
      replace_directives_are_listed}`.
    - Through the public result: `go_invalid_go_mod_disables_resolution` (located config limit, no
      proof), `go_replace_directive_limits_its_routes`, `go_without_go_mod_resolves_only_its_directory`.
  - Swift `Package.swift` custom layout: `swift_custom_target_layout_disables_resolution`.
  - First-pass regression set: `resolution_{rust,ecma,python}` (73) unchanged and passing.
  - Shared search fixes: `c_member_evidence_is_owned_by_its_function` (owner via body span) and
    `cpp_written_base_class_is_resolved` (qualified base is `Extends`).
  - Shipped binary: `changed::blast_radius::go_resolved_and_limited_dependents_agree_with_refs`,
    `symbols::refs::second_pass_languages_prove_uses_in_other_files`,
    `refs::constructed_types_and_implicit_members_are_callees_and_callers` (Java `→`) and
    `refs::invocation_kinds_decide_callees_callers_and_the_default_report` (C++ rooted `::f` `→`).
    The text assertions share `lists_row`, which accepts a proven `→` target. The L2 refs boundary
    golden was updated and passes.
- **Gates** (no subagent running):
  - Lint and tests:
    - tree-hugger `just lint`: clean.
    - tree-hugger `just test`: 6311 passed, none at or above 5 s. Two earlier runs each stopped at one
      CLI refs text assertion (Java, then C++): new proven `→` targets, fixed as above.
    - tree-hugger `just test-l2`: 37 passed.
    - `just check-tier-coverage tree-hugger`: nothing stranded.
    - sniff `just lint`: clean; sniff `just test`: 3868 passed, none slow.
  - CI scope: `affected_scope.py` over the working tree selects sniff, tree-hugger, tree-hugger-cli
    (`change_class: package`), a narrowed darkmatter cell (skill files are test inputs:
    `shipped_schema_corpus` 12 passed) and the test-toolkit lint companion (`just archive-path-guard`
    in `tools/test-toolkit`: 2 passed).
  - Sniff's 24 reverse dependencies were not run: the change only adds a public function, and
    `go_module_name_from_content` keeps its behavior (covered by Sniff's own suite).
  - Windows (`just cross-check <pkg> --os windows`, first attempt). Nextest assertions passed.
    The Tree Hugger L1 timing gate failed.
    - tree-hugger: 3518 passed. Slow: `symbols_cache_imports::stored_imports_…` 9.4 s and
      `symbols_cache_lexical::lexical_inventory_{js,ts}` 12.0/11.5 s, already slow on that host
      before this phase. Both exceed the loaded-host limit of 10 s.
    - tree-hugger-cli: 2767 passed, 37 skipped. 27 slow: the `index_corruption::{main,linked}_*` and
      `ownership::nested_candidate_alias_*` cases recorded slow there before. None of this phase's
      tests is slow.
    - sniff: 2767 passed, none slow.
    - `os_failing` is not set.
  - macOS and WSL2: **not run (infrastructure).** `just cross-check tree-hugger --os macos` and
    `just cross-check tree-hugger --os wsl` (and the same for `tree-hugger-cli`) stopped before any
    test with `Host key verification failed.` on the SSH hop to `bolt` and `build-wsl`. A
    non-interactive session cannot accept a host key, so no attempt was made to bypass the check.
    Outstanding evidence: macOS L1 for tree-hugger, tree-hugger-cli and sniff, which a pull request's
    CI proves; WSL2 L1, which the nightly proves; and the WezTerm and Kitty L2 backends on hosts
    where they are configured. Locally, `just test-l2` ran every backend available on this host.
- **Acceptance checklist.**
  - Per-language proof and limit behavior: the `resolution_*` suites.
  - Dangling removals: each suite's `*_removed_*`/`*_deleted_*` tests.
  - Config limits: the Go, Swift and tsconfig cases.
  - Refs and blast radius through the binary: the CLI tests above.
  - Skipped work (no base inventory without removals, count/no-dependents): Phase 5's work-counter
    tests, unchanged and passing.
- **Spec departures**:
  - `cross_file_resolver_unavailable` was removed (the spec lists it as a limit).
  - C/C++ and Bash/Zsh are one resolver each.
  - The language tables were written after the resolvers landed, with no "planned" phase.
  All three are in `decisions_for_review`.

Phase 6 complete: all seven tasks are checked off and the local Linux gates are green. The
Windows timing gate is red. macOS and WSL evidence is outstanding because of the SSH host-key
failure, which leaves their general verification to CI.


### 2026-11-27 review correction

The Windows summaries previously described the runs as passing or the
gates as green, using Nextest's passing assertion counts. The timing gate
is separate. The Windows rig's saved duration records give 12.028 s for
`symbols_cache_lexical::lexical_inventory_js` and 11.518 s for
`symbols_cache_lexical::lexical_inventory_ts` in the Phase 6 package
run, both beyond the 10 s allowance for a loaded host. A targeted
`just test` rerun on the existing rig checkout measured 10.435 s
and 8.834 s, respectively. The rig record also identifies the import
case previously abbreviated as `stored_imports_…` as
`stored_imports_actual_statement_boundaries_and_roles_survive_every_projection`.
Its 9.447 s package result and 6.870 s serial rerun both exceed the
ordinary five-second threshold. The review also ran the Windows package
suite on the same feature checkout. Nextest passed all 6,285 assertions
and the timing recorder
counted 52 cases at or above five seconds. The three cases named above
reached 13.455 s, 12.934 s and 11.628 s in that run. The review records
the rest of the package timings and the isolated reruns.

### 2026-11-27 review 2 correction

The Phase 4 summary described reuse of the comparison's captured current
bytes without qualifying which bytes reach the package search. Reuse only
applies to files retained in the comparison result. In a scratch checkout
with a changed TypeScript API, a staged caller restored on disk, a
comment-only caller edit and a caller outside `--file api.ts` were read in
comparison and again during package inventory. Linux
`strace -f -yy -e trace=openat,read` showed separate content reads by the
comparison thread and inventory workers after Git status. A retained
comparison row reused its bytes, and a changes-only run omitted the later
inventory read.


### 2026-11-27 review 4 correction

The Phase 5 decision described a missing answer as proof that every
supported path was checked. That is the intended contract. In the
review 4 CLI probe, `hug blast-radius --json gone` reported
`resolved / dangling: true` for a caller whose Python re-export had been
redirected to a file with an unfinished declaration, along with the
file's syntax error. The qualified-base example describes the original
control. Running `hug blast-radius --json Shape` with
`from . import api as Shape` and `class Kid(Shape.Shape): pass`
produced a relation at the alias and a second site at the terminal name.
[Review 4](review-4.md)

### 2026-11-27 review 5 correction

The Phase 5 description of written member types and cross-file trait impls
was broader than the verified behavior. A generic written type can still
bind to a concrete type of the same name. In a scratch Cargo crate,
`Kid::make::<Other>()` returned `Other`, but deleting the concrete `Kid::x`
made `hug blast-radius --json x` claim a dangling field use. The caller
compiled after the deletion and the report agreed across cache states.
Cross-file impl members have separate index coverage. Moving an empty
trait impl to another file yielded a resolved usage in `hug blast-radius`
where the written token should retain its relation kind. [Review 5](review-5.md)

### 2026-11-28 review 6 correction

The Phase 5 decision list said an invalid Cargo manifest disabled the
Rust resolver. That described the original implementation. It now
disables package-dependent binding while preserving authored impl
syntax. The public blast-radius regression with an invalid pinned
manifest passed in the independent Level 1 run. It asserts a limited
`implements` site with `unsupported_config`, preserving both the
authored relation and the configuration failure.
[Pinned-manifest fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L522)

### 2026-11-28 review 7 correction

The Phase 5 outside-path summary described external names as excluded
without qualifying the receiver path. A scratch crate compiled by
`rustc` used `std::ops::Range as Box` and took `Box<Old>::start` as an
`Old` value. The uncached, cold and warm `hug blast-radius --json start`
reports all credited the range's field to `Old::start`. The Rust member
summary now also records that a typed `let` can take effect inside its own
initializer. `hug blast-radius --json --no-cache x area` credited an
initializer's parameter field and call to the newly declared type even
though the compiler resolves the initializer against the parameter.
[Review 7](review-7.md)

### 2026-11-28 review 8 correction

The Phase 5 summary still described the earlier foreign-pointer unwrapping
as current behavior. The Level 1 foreign-field and incoming refs fixtures
show that `Range as Box` now retains its external identity, while an actual
standard `Box` still gives field proof. At Review 8, the distinction between external and missing declarations
was still incomplete in ordinary path and relation lookups. The compiled
re-export replacement then produced dangling rows in
`hug blast-radius --json --no-cache --depth 2` even though its new
standard-library targets remained callable. [Review 8](review-8.md)

### 2026-11-28 review 9 correction

The Phase 5 summary still described the outside-path miss in present tense.
The compiled bridge replacement used for Review 8 now gives
`outside_scope` for its calls and authored trait relation, without any
dangling or depth-two row, in disabled, cold, and warm CLI runs. At that
review, explicit prelude globs still lost the conversion-trait alternative
for dot calls in the compiled `value.into()` comparison. Review 9 also
checked the documented macro-path support against the complete symbol
index and the shipped CLI. Its opening build captured `Value::default()`
in ordinary code, and captured only the raw spelling
`Value::r#default()` in a macro argument. [Review 9](review-9.md)

### 2026-11-28 review 10 correction

The preceding entry used present tense for two observations from before
the Review 9 repair. The public Level 1 tests now capture both macro
spellings at their written sites and keep the surviving explicit-prelude
conversion limited without a relay. The current complete-index and
blast-radius assertions verify those results. An implicit Rust 2018
prelude and a binding declared inside a macro argument are separate
cases tracked in Review 10.
[Macro fixture](../../lib/tests/l1/resolution_rust.rs#L579) ·
[Authored prelude fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3676) ·
[Review 10](review-10.md)

### 2026-11-28 review 11 correction

At Review 11, the resolver mounted the conventional `build.rs` whenever
that file was present. Offline Cargo metadata confirmed that Cargo can
disable it with `build = false` or select a different script by path. The
CLI at that iteration still resolved the conventional script's helper in
both cases and left the custom script's helper limited. [Review 11](review-11.md)

### 2026-11-28 review 12 correction

The earlier correction described unconditional `build.rs` selection in the
present tense. That was the behavior observed in Review 11. The current
resolver selects the conventional script when the setting is omitted or true,
selects nothing when false, and uses the authored script for an in-scope path.
The Level 1 build-selection test passed with exact live and pinned dependency
assertions for all four settings and for changes between them. The shipped CLI's
located build-configuration tests passed in the same run.
[Build-selection test](../../lib/tests/l1/resolution_rust.rs#L1517) ·
[CLI test](../../cli/tests/changed/blast_radius.rs#L1624)
