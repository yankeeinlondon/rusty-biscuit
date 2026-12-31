---
kind: plan
created: 2026-12-30
status: planned
phase: 1
total-phases: 4
agent: "claude/opus"
yolo: "true"
spec: 2026-12-30-fast-find-files
packages:
    - biscuit-file
    - darkmatter
---

# Plan: make file searches fast during composition

## Summary and Definition of Done

One `find_files()` call costs about 13 seconds because `md compose` runs the
same search 4 times (body) or 6 times (frontmatter), and each search reads all
39,700 directories. The work has three parts:

1. **biscuit-file, directory check.** Decide from the pattern whether a
   directory can hold a match, before opening it.
2. **biscuit-file, walker.** Replace `walkdir` with a walk that applies that
   check at the parent, rejects files before building paths, and reads large
   trees on several threads.
3. **Darkmatter, reuse.** Keep each successful listing in the command's
   `DataRuntime` until something may have changed files.

The work is done when all of these hold:

- [ ] On the measured checkout, with the installed `md`, one lookup adds less
      than **0.2 s** for `&{features,fixes}/*/spec.md` and less than **1 s** for
      `&**/fixes/**/{name}/spec.md`, compared with the no-lookup document.
- [ ] The shallow pattern opens only the root, `features/`, `fixes/`, and their
      immediate child directories, proven by counted opens.
- [ ] Matches and their order equal those of an unpruned reference walk.
- [ ] A single lookup performs one listing across the reference check,
      pre-flight, and composition, in the body and in frontmatter. Repeating it
      adds none.
- [ ] A shell command or lifecycle action that may have changed files forces a
      fresh listing.
- [ ] Every existing glob test passes **unedited**, and `just test` and
      `just lint` pass in `biscuit-file/` and `darkmatter/`.
- [ ] `walkdir` is gone from biscuit-file, and the docs and skills match the code.

## Phase 1: Directory check

Goal: `may_list_below` answers precisely from the pattern. The walker is
unchanged in this phase.

### Necessary Rules

Paths are relative to the repository root. `glob/` means
`biscuit-file/lib/src/file_reference/glob/`, and `compose/` means
`darkmatter/lib/src/markdown/compose/`.

#### Directory check

**R1. Decide with a lazy DFA built from globset's own regex.** Compile
`matcher.glob().regex()` with `regex_automata::hybrid::dfa::DFA`. A directory is
viable when feeding its root-relative text plus a trailing `/` does not reach a
dead state.

- Evidence: a prototype gave the right answer for every row in the spec's table,
  for `{a/b,c}/*.md` (alternatives that span a slash), and for `**`.
- It also handles a case a component splitter would get wrong. globset lets a
  class match `/`: `x[!a]y.md` matches `x/y.md`, and so does `x[+-9]y` for `x/y`.
  The current `max_depth` counts slashes, so it can prune or hide errors wrongly
  for such patterns.
- Using the same regex as the matcher means the two cannot disagree. No pattern
  text is split on slashes or commas.

**R2. DFA settings.** `MatchKind::All`; syntax `utf8(false)` and
`dot_matches_new_line(true)`; thompson `utf8(false)`;
`skip_cache_capacity_check(true)`; anchored start. Scan the whole relative path
from the start state for each directory, and never store a state between calls,
because a cache clear invalidates it. A build error or a `CacheError` means
"viable". Keep caches in a `regex_automata::util::pool::Pool` so that
`may_list_below(&self)` stays `Send + Sync`, which Claudine's `filter_entry`
closure requires.

**R3. Dependency.** Add `regex-automata = { version = "0.4", optional = true,
default-features = false, features = ["std", "syntax", "hybrid"] }`, enabled by
`file-reference` only. It is already in `Cargo.lock` (0.4.19) through `globset`,
so no crate is added to the workspace.

**R4. Meaning of the check for one positive pattern.** For a directory `dir`,
given the roots already walked (`settled`):

1. Find the pattern's first root that contains `dir` (its owner).
2. Return `true` when a root that precedes the owner (any root, if there is no
   owner) lies strictly below `dir` and is not in `settled`.
3. Otherwise, with an owner: return `true` for the file-name view, else the DFA
   answer for `dir` relative to the owner.
4. Otherwise return `false`.

Exclusions are never consulted. The set answers `true` when any positive pattern
does. The public `may_list_below(&PathIdentity)` keeps its signature and passes
no settled roots.

- Evidence: `owning_root` judges a file only against the first root containing
  it, so a later nested root can never own a file under an earlier one.
- Nested roots must stay open because a file is listed by the first pass that
  reaches it. Pruning them would move files to a later pass and change order.
- `settled` avoids a new false error. For `^*.md`, an unreadable directory
  between the repository and an already walked package hides nothing.

**R5. Remove `max_depth`, `could_match_below`, and `walk_identity`.** R4 replaces
all three. Their only users are `list.rs` and `roots.rs`.

#### Walker

**R6. Replace `walkdir` with `std::fs::read_dir`.** `walkdir` 2.5 opens a
directory in `handle_entry` before yielding it, so a filter is too late.
Claudine, research, and sniff keep their own `walkdir` dependency.

**R7. Never keep a `DirEntry`.** On Unix it holds the directory handle open.
Handle each entry while reading, and push only child paths onto the pending
list. Each worker then holds one open directory, at any depth.

**R8. Walk in parallel, starting sequentially.** Read the first 64 directories
on the calling thread. If directories are still pending, continue with
`std::thread::scope` and `min(available_parallelism, 8)` workers sharing one
pending list. Use no new dependency.

- Evidence, measured on this checkout (39,656 directories, 561,683 files,
  32 cores): directory reading alone takes 1.03 to 1.05 s on one thread, with no
  matching. A single-threaded walk therefore cannot meet the 1 s target, which
  is the spec's condition for parallel traversal.

  | Threads | 1 | 2 | 4 | 8 |
  | --- | --- | --- | --- | --- |
  | Full recursive search | 1.20 s | 0.66 s | 0.35 s | 0.19 s |

- The shallow pattern takes 0.5 ms and 12 directories, so it never starts a
  thread.
- The spec's 0.2 s `find` figure comes from a parallel shell wrapper. GNU `find`
  takes 1.5 s on the same tree.

**R9. Sort everything a walk produces.** Within one root, sort matches as today
(depth, then component by component), and sort `skipped` the same way. Report
the failure with the smallest hidden depth, then the smallest path. `skipped`
and the choice among several errors follow raw directory order today, so this
only makes them repeatable.

**R10. Which directories a pass opens.** Open a directory only when it is the
current root, below it, or an ancestor of it, **and** the R4 check passes with
the already walked roots as `settled`. Apply the same test to the starting
directory. The ancestor case is real: a literal directory that is a symlink to
a parent of the root makes the walk start above the root.

**R11. Which failures count.** Hidden depth is the depth below the current root
of the shallowest file the failure may hide.

| Failure | Counts when | Hidden depth |
| --- | --- | --- |
| Cannot open a directory | always; R10 already proved it relevant | its depth + 1, or 1 for an ancestor of the root |
| Error while reading entries | always; names the directory | the directory's depth + 1 |
| Cannot read an entry's type | the entry would be admitted as a file | the entry's depth |
| Cannot read an entry's type | otherwise, if R10 would open it as a directory | the entry's depth + 1 |
| Cannot examine a matched link's target | always; names the link | the link's depth |

`NotFound` and `NotADirectory` stay silent everywhere. The `first_root_only`
comparison in `PreparedSet::list` is unchanged.

**R12. Early file rejection.** Per directory, compute for each positive pattern
the text of the directory relative to its first containing root. Per file,
append the name to a reused buffer and run the existing `GlobMatcher`, plus the
name alone for the file-name view. If no positive pattern accepts, drop the
file. Otherwise build the `PathIdentity` and call the unchanged `admitting`,
which stays the authority for exclusions and for the link boundary.

- This cannot reject wrongly: any root that owns a file with a non-empty
  relative path also contains the file's directory.
- Only admitted files go in `examined`. Admission depends on the file's identity
  alone, so a file rejected in one pass is rejected in every pass.
- Text stays lossy for matching, as in `judge`. Identity, sorting, and returned
  paths use the original names.

**R13. Injected directory reader.** `PreparedSet::list` calls a private
`list_with(first_root_only, reader)`, where `reader` is
`Fn(&Path) -> io::Result<ReadDir> + Sync`. Production passes `std::fs::read_dir`.
Tests pass a reader that records opens or returns an error, which also covers
read failures on Windows. Add no Cargo feature or global counter.

#### Reuse in Darkmatter

**R14. The searches being repeated.** Stack traces of the installed `md` show
these searches. All use the one `DataRuntime` created in
`darkmatter/cli/src/commands/compose.rs`.

| Stage | Body | Frontmatter |
| --- | --- | --- |
| Reference check (`reference/graph.rs`, `prepare_content`) | 1 | 1 |
| Pre-flight (`compose/preflight/collect.rs`) | 1 | 2 |
| Composition: pre-flight inside the root pipeline | 1 | 2 |
| Composition: the stage itself | 1 | 1 |

**R15. Remove no evaluation.** Each stage records its own observations and
warnings and may defer its result, so dropping one would change observable
behavior. Reuse removes the cost.

**R16. The key comes from biscuit-file.** Add to `glob/mod.rs`:

```rust
impl GlobReference {
    /// Like `prepare`, but reports why a pattern cannot be rooted.
    pub fn try_prepare(&self, ctx: &FileResolutionContext)
        -> Result<PreparedGlobReference, GlobReferenceError>;
}
impl PreparedGlobReference {
    pub fn list_files(&self) -> Result<GlobListing, GlobReferenceError>;
    pub fn listing_key(&self) -> GlobListingKey;
}
/// Opaque: equal keys mean the same search.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GlobListingKey { /* private */ }
```

- The key holds, per pattern in order: `negated`, the file-name-view flag, the
  final glob text (after prefix and `{{VAR}}` substitution), the tree boundary,
  and each root's spelling, identity, and starting directory. Store spellings as
  `OsString`, because `PathBuf` equality ignores some spelling differences.
- `file_resolution_context_identity` is not used. It is a 64-bit hash that also
  covers the source path and the whole environment, so documents in two folders
  could never share an `&` search.
- Export `GlobListingKey` beside `PreparedGlobReference` in
  `file_reference/mod.rs` and `lib.rs`. `GlobReference::list_files` becomes
  `try_prepare(ctx)?.list_files()`.

**R17. Where listings live.** Add a `listings` map to `Generation` in
`compose/expression/data/runtime.rs`, so `invalidate` clears it together with
the other layers. Generalize `single_flight` over its error type, with a
predicate naming the errors to discard: `is_deferral` for existing layers, every
error for listings. Callers already waiting on a failed search receive its
error; the next caller searches again.

- A late search finishes into its old generation's slot, as `load_raw` does, so
  it cannot populate the new one.
- Expose it as `DataRuntime::list_glob(key, search) ->
  Result<Arc<GlobListing>, Arc<GlobReferenceError>>`.
- Add `listings` (searches run) and `listing_hits` to `DataRuntimeStats`. No code
  builds that struct field by field except `Counters::snapshot`.

**R18. Order inside `find_files_fn`.** Null check, parse, slot gate, passive
deferral, `try_prepare`, `list_glob`, warnings, permission filter, observation.
This is today's order with the last search step split in two. Filter into a new
list and never change the shared one.

**R19. Invalidation needs no new call.** `invalidate_data_memo` already runs
after each executed shell command (`shell_expansion/mod.rs`), and after each
lifecycle side effect, attempted edit, and lifecycle shell step (`md_host.rs`),
including failures. A cached command does not call it.

**R20. Claudine needs no change.** Its lifecycle builds a new context, with its
own `DataRuntime`, for every expression
(`document_expression_resolution_context` in
`claudine/lib/src/composition/mod.rs`), so nothing is reused across its actions.

**R21. `::file-links` is not cached.** The spec limits reuse to the expression
handler. `file_links/discovery.rs` still gains from the faster walk.

**R22. No spike and no new baseline.** The spec's timings and the measurements
above answer every performance question.

### Wave 1

- [ ] **Add dependency**
    - Apply R3 in `biscuit-file/lib/Cargo.toml`. Keep `walkdir` until Phase 2.
    - Confirm that `Cargo.lock` gains only a dependency line for `biscuit-file`.

### Wave 2 (after Wave 1)

- [ ] **Build check**
    - In `glob/roots.rs`, build the DFA in `prepare()` and store it on
      `PreparedPattern`. Put the DFA type in a new `glob/reach.rs`, gated on
      `file-reference`.
    - Rewrite `may_match_below` to R4 and pass `settled` through
      `PreparedSet::may_list_below`.
    - Until Phase 2 replaces the walker, point its `relevant_depth` at the new
      check, then remove the items in R5.
    - Update the doc comments on `PreparedGlobReference::may_list_below`.

### Wave 3 (after Wave 2; tasks can run concurrently)

- [ ] **Unit tests**
    - In `glob/reach.rs`, cover the spec's three patterns, braces within a
      component and across a slash, `**` at the start, middle, and end, `[ab]`,
      `[!a]`, `[+-9]`, a non-ASCII name, and a pattern with 25 `?`.
    - Add a `proptest`: whenever the matcher accepts a path, every ancestor
      directory of that path is viable.
- [ ] **Public tests**
    - Extend `biscuit-file/lib/tests/l1/glob_reference/prepared.rs` without
      editing its existing tests. Cover the shallow brace pattern, a substituted
      `{{VAR}}` holding glob characters, a nested root, and an exclusion.

### Checkpoint

- [ ] In `biscuit-file/`, `just test` and `just lint` pass.
- [ ] The consumers pass:
      `just test` in `simplified-schema/` and
      `just test-slice 'test(/schema_completion/)'` in `claudine/`.

## Phase 2: Walker

Goal: `list_files`, `take_first`, and `%` references use the fast walk.
Prerequisite: Phase 1.

### Wave 1

- [ ] **Replace walker**
    - Rewrite `PreparedSet::walk` in `glob/list.rs` to R6 to R13. Leave
      `merged_roots`, `outermost`, `admitting`, `escaping_target`, and
      `link_to_file` as they are.
    - Workers collect their own matches, skipped links, and failures. Merge them
      after the threads join, then sort (R9) and update `examined`.
    - Add `PathIdentity::child(&self, name: &OsStr)` as `pub(crate)`, so a
      child's identity is not parsed again from its full path.
    - Risk: a worker must not stop while another can still add directories.
      Track the number of active workers with the pending list, under one lock.
- [ ] **Drop walkdir** (after Replace walker)
    - Remove it from `biscuit-file/lib/Cargo.toml`: the dependency, the feature
      entry, and the feature comments.

### Wave 2 (after Wave 1; tasks can run concurrently)

- [ ] **Open counts**
    - Add `glob/list/tests.rs` using the R13 reader on a temporary tree.
    - The shallow pattern opens exactly the root, `features/`, `fixes/`, and
      their immediate children, even beside `target/` and deeper folders.
    - A tree with more than 64 directories gives the same result as an
      unpruned walk, which exercises the parallel path.
- [ ] **Reference comparison**
    - In the same test module, write a plain recursive walk with no pruning and
      no early rejection, which judges every file with `admitting`.
    - Compare ordered matches and skipped links for braces, classes (including
      `[!a]` across a slash), a substituted literal, `**`, the file-name view,
      overlapping and nested roots, exclusions, hidden, ignored, and
      `_`-prefixed files.
    - Include a file link, a link that leaves the tree, a dangling link, a
      directory link, and a literal directory linking to a parent of the root.
      Create links with the `link_dir` and `link_file` approach from
      `tests/l1/glob_reference/mod.rs`.
    - On Linux only, include two names that differ only in invalid UTF-8.
- [ ] **Read failures**
    - With an injected `PermissionDenied`: `target/` is never opened by the
      shallow pattern, while `fixes/item/` fails it and is named.
    - For first-match searches, a failure at or above the winning depth is
      reported, and a deeper one is not.
    - An unreadable directory between the repository and an already walked
      package does not fail `^*.md`.
    - `NotFound` for a listed child is silent.
    - Add the real `chmod` version of the first case to
      `tests/l1/glob_reference/unreadable.rs`.
- [ ] **Identity parity**
    - Assert that `child(name)` equals `PathIdentity::new(&path.join(name))`,
      including a verbatim path on Windows.

### Checkpoint

- [ ] In `biscuit-file/`, `just test` and `just lint` pass, with no edits to
      existing glob tests (`git diff` shows additions only under
      `tests/l1/glob_reference/`).
- [ ] `cargo tree -p biscuit-file -e normal` lists no `walkdir`.

## Phase 3: Reuse in Darkmatter

Goal: one listing per distinct search between changes. Prerequisite: Phase 2.

### Wave 1

- [ ] **Listing key**
    - Add the biscuit-file API in R16.
    - Test that the key is equal for one search prepared twice and for `&` from
      two folders. Test that it differs for `./*.md` in two folders, a different
      `{{VAR}}` value, a root spelled through a link, a changed boundary
      (`allow_external_relative`), and reordered roots.

### Wave 2 (after Wave 1)

- [ ] **Memo layer**
    - Generalize `single_flight` and add the `listings` map, `list_glob`, and
      the two counters (R17).
    - Update the module documentation, which describes the layers.

- [ ] **Wire handler** (after Memo layer)
    - Change `find_files_fn` in `compose/expression/functions/fs.rs` to R18.
    - `list_glob` returns `Arc<GlobReferenceError>`, which is the type
      `ExpressionError::GlobReference` already holds.

### Wave 3 (after Wave 2; tasks can run concurrently)

- [ ] **Memo tests**
    - In the `runtime.rs` test module, follow the existing barrier tests:
      concurrent callers share one search, a search finishing after
      invalidation does not populate the new generation, an error is not kept,
      and an empty listing is kept.
- [ ] **Stage tests**
    - Add `darkmatter/lib/tests/l1/find_files_reuse.rs` and register it in
      `tests/l1/main.rs`.
    - Follow `the_reference_check_preflight_and_composition_read_once` in
      `load_data_runtime.rs`. Assert `listings == 1` after the reference check
      and still 1 at the end, with `listing_hits` growing at each stage, for the
      body and frontmatter separately. Repeating the lookup keeps it at 1.
    - Two document folders using `./*.md` give two listings and different
      files. Two runtimes share nothing.
    - `find_files(null)` changes neither counter.
- [ ] **Per-use checks**
    - Reuse still records the skipped-link warning and one `Glob` observation
      per evaluation, and adds nothing to the read set.
    - Two slot sessions with different permissions share one listing and see
      different files. Use the `Home` fixture in `tests/l1/slot_permissions.rs`.
    - A passive session that declares a new matching file defers the result even
      when the listing is already held.
    - Unix only: a search that fails on an unreadable directory succeeds after
      the permission is restored, in the same runtime.
- [ ] **Change tests**
    - Start from an empty result. A shell command that creates a match makes the
      next lookup list it, and so does a command that writes and then fails.
    - A cached repeat of a command leaves the listing in use.
    - A lifecycle `ensure_file` between two lookups causes a new listing. Follow
      `read_write_read` in `load_data_runtime.rs`.

### Checkpoint

- [ ] `just test` and `just lint` pass in `biscuit-file/` and `darkmatter/`.
      Run the two areas concurrently.

## Phase 4: Documentation and measurement

Goal: the documents match the code and the targets are measured. Prerequisite:
Phase 3.

### Wave 1 (tasks can run concurrently)

- [ ] **biscuit-file docs**
    - `biscuit-file/docs/topics/file-references.md`, "Glob References": the
      bounded and recursive examples from the spec's table, the new error
      behavior (an unreadable `target/` no longer fails the shallow pattern),
      and the new API. Replace the text saying that slashes bound depth.
      Update the feature table.
    - `biscuit-file/docs/dependencies.md`: replace the `walkdir` entry with
      `regex-automata`.
    - Update `walkdir` mentions in `biscuit-file/lib/README.md`,
      `biscuit-file/lib/src/lib.rs`, `biscuit-file/justfile`,
      `tests/l1/reference_syntax_only.rs`,
      `simplified-schema/docs/topics/features.md`,
      `simplified-schema/docs/topics/host-capabilities.md`, and the comment in
      `simplified-schema/lib/Cargo.toml`. In statements that the syntax-only
      build carries no `walkdir`, name only `gix`.
    - Root `docs/dependencies.md`: add `regex-automata`. Keep `walkdir`, which
      other packages use.
- [ ] **Darkmatter docs**
    - `darkmatter/docs/topics/darkmatter-expressions.md`, "Finding Files": both
      examples, which directories each reads, the error behavior, when a
      listing is reused, and the freshness limit from the spec.
    - `darkmatter/docs/topics/caching.md`: listings as a further layer of the
      memo, their key, what ends reuse, and that errors are not kept.
    - `darkmatter/docs/topics/compose-requests.md`, "One data runtime per
      command": add listings to what the passes share.
- [ ] **Skills**
    - `.claude/skills/biscuit-file/`: `SKILL.md`,
      `references/architecture.md`, `references/api.md`, and
      `references/file-references.md`.
    - `.claude/skills/darkmatter/`: the `find_files` entries in `compose.md` and
      `requests.md`.

### Wave 2 (after Wave 1)

- [ ] **Measure targets**
    - Run `just install` in `darkmatter/` to install `md`.
    - Create three untracked documents at the repository root: no lookup, the
      shallow lookup, and the recursive lookup with
      `{2026-12-30-fast-find-files}` as the name.
    - On an otherwise idle host, run `md compose` once on each as a warm-up,
      then five times each. Subtract the no-lookup median from each lookup
      median.
    - Delete the three documents. Record the medians, file and directory counts,
      and core count in `implementation-log.md` beside this plan.
    - A missed target is recorded as missed, and its box in the Definition of
      Done stays unchecked. Do not add timing to an automated test.
- [ ] **Final validation**
    - Run after the measurement, so that test load does not affect it.
    - `just test` and `just lint` in `biscuit-file/`, `darkmatter/`, and
      `simplified-schema/`, and
      `just test-slice 'test(/schema_completion/)'` in `claudine/`.
    - Windows and WSL2 run after the merge to `main`, following the repository's
      CI policy. Record that they have not run yet.

### For the review after the final phase

These are built as described and need no approval during implementation:

- Large searches use up to 8 threads (R8).
- `skipped` links and the choice among several errors now have a fixed order
  (R9).
- `::file-links` gets the faster walk but not reuse (R21).
