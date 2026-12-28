---
kind: plan
total-phases: 7
created: 2026-12-27
status: "planned"
phase: 1
agent: "claude/opus"
yolo: "true"
spec: 2026-12-27-better-test-reduction/spec.md
---

# Plan: reduce testing by identifying which Rust symbols changed

## Summary and Definition of Done

A Rust edit that only changes formatting will select no symbol, test, lint or
compile check, and will leave earlier evidence usable. Tests that read the file
as text still run. Symbol analysis then gains finer change classes and follows
uses into dependent packages. The candidate report uses that to propose smaller
test lists for shipped code. Those proposals stay advisory.

| Plan phase | Spec phase | Result |
|---|---|---|
| 1 | 1 | Tree Hugger computes the normalized digest and drops formatting from impact |
| 2 | 1 | Evidence client knows who reads Rust as text; identity algorithm 3; local cache |
| 3 | 1 | The planner excludes formatting and selects text readers |
| 4 | 2 | `visibility` and `attributes` classes, reordered members, report versions |
| 5 | 2 | `snapshot::analyze` follows uses across packages and marks implicit dispatch |
| 6 | 3 | Candidate document version 2 and its reader |
| 7 | 3 | Local replays, documentation, final validation |

The spec's own Phase 4 (prompt integration) is follow-up work and is not here.

**Done means all of these hold:**

1. A fixture commit with a nonempty, supported `rustfmt` diff plans zero cells,
   and evidence recorded before it qualifies after it.
2. A mixed commit plans the same cells and tests as its meaningful edit alone.
3. Each normalization rule has a positive fixture and a paired edit that is
   reported as a real change.
4. The four executable controls (`line!`, `column!`, an `include_str!` of its own
   source, a user-defined `vec!`) keep their checks and refuse stale evidence.
5. Frozen digests, `gate-input/v3` and `identity_algorithm: 3` are tested together.
6. Decisions are identical with the cache on, off, damaged and cold.
7. `hug blast-radius` writes `report_schema_version` 3, Darkmatter's repository
   report writes version 2, and the candidate document is version 2. Every reader
   moved in the same phase as its writer.
8. The plan for a shipped-code change is byte-identical with and without
   `--candidate-out`.
9. Every page in the spec's "Documentation to update" describes the built behavior.
10. `just test` and `just lint` pass for `tree-hugger`, `evidence-client`,
    `ci-planner`, `darkmatter`, `claudine`, `change-detection`, `tools/test-toolkit`
    and `repo-deps`; `just test-l2` passes in each of those areas that has L2 tests.

### Working rules for every session

- The session is non-interactive. Repeat this in the brief of any sub-agent.
- Stay on the current branch and worktree. Do not commit, push, or run
  `cargo fmt` unless the session's own prompt says so.
- The working tree holds uncommitted work from `2026-12-26-test-once` in
  `evidence-client/` (`cli/src/`, `lib/src/{config,contracts,keys,plan_publication}.rs`,
  `plan_contract/transport.rs`, `retention/`, `storage/`, L1 tests, docs) and in
  `docs/cicd/{evidence,schema-versions}.md`. Preserve it: edit around it, never
  restore or stash these files. `git_inputs/` is untouched by that work.
- Use `just` recipes. While iterating use `just test-slice '<filterset>'`.
- Load the `tree-hugger`, `rust-testing`, `rust-devops` and `os` skills before
  working in their subjects.
- Disposable repositories belong in a temporary directory. A `git clone --shared`
  there is allowed; a new worktree or branch of this repository is not.

### Input Robustness Matrix

It applies to every reader this plan adds or changes. Text grammars (Rust source),
writers and renderers are outside it.

| Surface | Loader | Phase |
|---|---|---|
| S1 `scripts/ci/gate-input-policy.json` | `evidence-client/lib/src/git_inputs/policy.rs` | 2 |
| S2 `source-readers` in `Cargo.toml` | `validate_source_readers` in `ci-planner/lib/src/policy/package.rs`, and `evidence-client/lib/src/git_inputs/routes/manifest.rs` | 2 |
| S3 local digest cache file | `evidence-client/lib/src/git_inputs/rust_facts/store.rs` | 2 |
| S4 candidate document version 2 | `read_document` in `scripts/ci-rollup-candidates.rs` | 6 |

**Default outcome:** the loader refuses the document and names the location of the
problem. A test covers absent, `null`, wrong type, empty, duplicate, unknown key,
and wrong element type, once per field validator. Not-an-object, truncated, not
UTF-8, wrong version, and duplicate-key documents are covered once per loader.

| Exception | Outcome |
|---|---|
| S2 key absent | No declarations; valid |
| S2 `reads = []` | Valid: the file reads no Rust source |
| S2 malformed, read by the evidence client | The package's declarations count as unknown, so its open reads stay unresolved. The planner refuses the same manifest |
| S3 any problem at all | The whole file is ignored, facts are recomputed, and the file is replaced. Never an error, never a partial read |
| S4 `tiers[].environments = []` | Valid only for `role: "dependent"` |
| S4 `changes[].direct = []` | Valid: no test was named |

Tests run in process at the loader's public API. One CLI spawn per surface proves
wiring, for S4 only, because S1 to S3 have no command of their own. Each table of
cases keeps one valid control row. Before closing the phase, search the changed
files for `#[serde(default)]`, `Option<T>` that merges absent with `null`,
`filter_map(.. as_str())`, `unwrap_or_default()` and `.ok()`, and remove each one
that hides a malformed value.

## Phase 1 — Normalize Rust and drop formatting from impact

Area: `tree-hugger`. No other package changes.

### Necessary Rules

Each rule is settled. Later phases refer to them by number.

**R1. Tree Hugger owns the normalization, in a new public module
`tree_hugger::rust_source`.**
Its surface is `NORMALIZATION_VERSION: u32 = 1`, `describe(&[u8]) -> RustSourceFacts`
and `describe_all`, which runs `describe` over many blobs with `rayon`.
`RustSourceFacts` holds:

- `normalized: Option<String>`: 64 hex digits of BLAKE3 through `biscuit-hash`;
- `assumed_macros`: standard macro names whose arguments were normalized (R4);
- `introduced_macros`: names this file defines with `macro_rules!` or imports
  from a path not rooted at `std`, `core` or `alloc`;
- `observes_location: bool` (R6);
- `reads`: the file's `InputReadFact`s;
- `open_reads`: root expressions whose path is not a literal (R9).

*Evidence:* the spec gives Tree Hugger the digest and `evidence-client` a
dependency on it. `tree-hugger/lib/Cargo.toml` already has `rayon` and
`biscuit-hash`. No crate below `tree-hugger` depends on `evidence-client`, so
there is no cycle. One parse per blob serves every consumer; the
[identity spike](spikes/identity-performance.md) shows parsing is 98% of the cost.

**R2. The digest is a hash of a normalized token stream.**
Each token contributes its Tree-sitter kind, its exact text, and whether it
touches the next token when both are punctuation. Node nesting is included.
CRLF is read as LF outside literals, because Git's conversion has already been
applied on both sides and a digest must not depend on it. An `ERROR` or `MISSING`
node, or bytes that are not UTF-8, give `normalized: None`.
*Evidence:* spec, "What the digest keeps" (jointness) and "Parse failure or
recovery yields no digest"; `syntax_failure` in `change/facts.rs` already detects
both node kinds.

**R3. These rewrites are ignored, and no others.**

| Rule | Exact scope |
|---|---|
| Layout and ordinary comments | Everywhere except literals, doc comments and raw regions (R4, R5) |
| Trailing comma | Call, method-call and macro-free argument lists; parameter lists; generic parameter and argument lists; `where` predicates; array expressions; struct expressions, patterns and declarations; tuple-struct fields; enum variants; `match` arms; `use` lists; tuples and tuple types of two or more elements. A one-element tuple keeps its comma. A list containing `...` or `..` keeps every comma |
| Import order | A maximal run of adjacent `use` items with no attribute, `pub` or glob. Blank lines and ordinary comments do not end a run, because layout never counts. Items are sorted by their normalized text, and so are the names inside one `use {…}` list without a glob |
| Adjacent derives | Two or more adjacent `#[derive(…)]` on one item whose traits are all in `Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default`, with no other attribute on the item except `#[doc]`, `#[allow]`, `#[expect]`, `#[must_use]`, `#[repr]`, `#[non_exhaustive]`. Trait order is kept |
| Doubled parentheses | `((e))` to `(e)`, where the outer pair is a parenthesized expression |
| Match-arm braces | A block holding exactly one expression, with no attribute, statement, label, `unsafe`, `async` or `const`, and no comment that is documentation |
| Final semicolon | After `return`, `break` or `continue` in the last position of a block |
| Default ABI | `extern fn` and `extern {` equal `extern "C" fn` and `extern "C" {` |

`mod` order is always kept.
*Evidence:* the spec's table; for `mod`, "Keep order if this requires facts
outside the file", and whether a sibling module defines a `macro_rules!` used
by the next one is such a fact. A glob or `pub use` can change what a name binds
to, so both keep their order.

**R4. Macro calls are raw text, except for a fixed list of standard macros.**
The list is `assert`, `assert_eq`, `assert_ne`, `debug_assert`, `debug_assert_eq`,
`debug_assert_ne`, `print`, `println`, `eprint`, `eprintln`, `format`,
`format_args`, `write`, `writeln`, `panic`, `unreachable`, `todo`,
`unimplemented`, `matches`, `vec`. Inside those calls layout and ordinary
comments are ignored and every token is kept, commas included. All other macro
calls, all `macro_rules!` bodies and `stringify!` hash their exact source text.
The listed name is also raw when the same file introduces it (`introduced_macros`).
*Evidence:* the shadowed `vec!` control in
[spike 1](spikes/formatting-equivalence.md). `assert_eq!`, `assert!`, `format!`,
`vec!`, `matches!` and `panic!` account for about 260,000 calls in tracked Rust,
so refusing them would leave most files without any benefit.

**R5. Attribute and derive macros keep exact tokens when known and raw text when not.**
Known names: derives `Serialize`, `Deserialize`, `JsonSchema`, `Error`, `Args`,
`Subcommand`, `ValueEnum`, `Parser`, `ToSchema`, and attributes `test`,
`tokio::test`, `tokio::main`, `rstest`, `rstest::rstest`, `serial`,
`serial_test::serial`, `async_trait`, `async_trait::async_trait`, `instrument`,
`tracing::instrument`, `traced_test`, `tracing_test::traced_test`. In an item that
carries one of these, layout and ordinary comments are ignored and no token
rewrite of R3 applies. Compiler attributes, and helper attributes belonging to
a known derive (`serde`, `schemars`, `error`, `source`, `from`, `arg`, `command`,
`clap`, `value`, `schema`, `case`, `values`, `default`), do not change an item's
treatment. An item carrying any other attribute or derive hashes its exact text.
*Evidence:* these names cover all but a few hundred of the uses counted in
tracked Rust. A proc macro receives tokens, not layout. The workspace's own
`ModelId` derive (`unchained-ai/model_id/src/lib.rs:46`, about 20 uses) is unknown
and stays raw.

**R6. A file that uses a source location keeps its raw identity everywhere.**
`observes_location` is true when the file contains `line!`, `column!`, `dbg!` or
`Location::caller`. Such a file is never formatting-only for any gate.
*Evidence:* the spec names `line!` and `column!` and says to keep raw identity
where observation cannot be ruled out. Tracked Rust outside spikes has zero uses
of `line!(`, `column!(` and `Location::caller`, so the rule costs nothing today.
`#[track_caller]` alone is not a use; backtraces are outside the guarantee.

**R7. The declaration comparison uses the same normalized tokens.**
For Rust, `Walk` in `change/facts.rs` reads the token stream of R2 to R5, so
`header`, `body` and `file_atoms` agree with the digest. A comparison whose two
digests differ while every declaration and file-level atom matches gets a new
`FileComparison::unexplained: bool`. Callers treat it as an ordinary file change.
`COMPARISON_REVISION` (`cache/storage/comparison.rs:15`) goes from 1 to 2.
`EXTRACTOR_REVISION` stays: symbol records do not change.
*Evidence:* spec, "The digest decides whether a file changed. The declaration
comparison then explains how."

**R8. A formatting-only change is reported and never seeds a search.**
`snapshot::analyze` keeps `include_formatting: true` so it can report the edit,
and gives a change whose classes are exactly `[Formatting]` no seed, no tests and
no uncertainty. `repository/code.rs:174` already skips it.
*Evidence:* `blast_radius/snapshot.rs:411` is why an edited test selects itself
today; the spec requires that to stop.

**R9. An open read is a compile-time root that the file uses without a literal path.**
Roots are the ones `package/references/rust/reads.rs` recognizes: `manifest_dir!()`,
`env!("CARGO_MANIFEST_DIR")`, and calls without a receiver to `repo_root()`,
`repository_root()` and `workspace_root()`. A method such as `repo.repo_root()` is
not one: it returns a repository found at run time. An `OpenRead` records the
anchor, the number of parents climbed, the line, `owner_name_start` and
`test_context`. It is not recorded when the only use of the root is `.display()`,
`strip_prefix(root)`, `.exists()`, `.is_dir()`, or `current_dir(root)` in a file
without the literals `ls-files` or `grep`.
*Evidence:* a scan of tracked Rust found 256 method uses against 395 bare or
passed roots in 163 files.

**R10. Digests are frozen.**
`tree-hugger/lib/tests/fixtures/normalized-rust/` holds one source per rule and
`digests.json`, which maps each to its digest under `NORMALIZATION_VERSION`. The
test's failure message says to raise `NORMALIZATION_VERSION`, `IDENTITY_ALGORITHM`
and the policy file together.

**R11. Depth, threshold and enforcement are settled by the spikes.**
Search depth is 3. Identical `rustfmt` output is never used as proof. Nothing in
this plan skips a test of shipped code. No wider spike is part of this plan.
*Evidence:* spec, "What the local spikes established".

### Wave 1

- [ ] **Normalizer core** — create `tree-hugger/lib/src/rust_source.rs` with R1 and R2
    - Export it from `lib.rs`; gate it on `lang-rust`; give each public item a doc comment.
    - Risk: Tree-sitter hides some anonymous tokens. Walk leaves, not named nodes.
- [ ] **Frozen fixtures** — write the sources of R10 and paired edits for every R3 row
    - Pairs that must differ include `(x,)`/`(x)`, `use a::*` reordered, `pub use`
      reordered, a derive split by `#[serde]`, `{ a; }`/`a` in an arm, `extern "system"`,
      whitespace in a string, in a doctest, and in a non-standard macro's arguments.
    - Add the `a+ =b`/`a += b` jointness pair and an enum with swapped variants.

### Wave 2 (after wave 1)

- [ ] **Rewrite rules** — implement R3, one function per table row
- [ ] **Macro policy** — implement R4 and R5 as two constant tables beside the rules
- [ ] **File facts** — fill `introduced_macros`, `observes_location`, `reads` and `open_reads`
    - Reuse `reads::extract`; add open-read collection there. Raise
      `INPUT_READS_REVISION` only when the stored `InputReadFact` shape changes;
      `open_reads` is returned separately and is not stored in the symbol cache.

### Wave 3 (after wave 2)

- [ ] **Shared tokens** — make `change/facts.rs` use the normalized stream for Rust (R7)
    - Other languages keep today's walk. Existing `change_compare.rs` and
      `comparison_facts.rs` expectations change only for the R3 rewrites.
- [ ] **Unexplained flag** — add `FileComparison::unexplained` and set it in `compare_units`
- [ ] **Quiet formatting** — apply R8 in `blast_radius/snapshot.rs` and its doc text

### Wave 4 — checkpoint

- [ ] **Agreement test** — for every fixture pair, assert that equal digests give no
      change other than `Formatting`, and that unequal digests give a change or `unexplained`
- [ ] **Line endings** — assert equal digests for one file with LF and CRLF, and that
      `ComparedSides::Checkout` and `Committed` classify it alike
- [ ] **Rustfmt sample** — run `spikes/formatting_probe.py`'s 300-file sample through `describe`
    - Record in `implementation-log.md` beside this plan: files recognized, and the
      remaining rewrites grouped by kind. The number is informational; no rule is
      added because of it.
- [ ] **Phase gate** — `just test` and `just lint` in `tree-hugger/`; all pass

## Phase 2 — Know who reads Rust as text, and hash accordingly

Area: `evidence-client`, plus manifests that gain declarations.

### Rules for this phase

**R12. `evidence-client` depends on `tree-hugger` with `default-features = false,
features = ["lang-rust"]`.** `Cargo.toml` profile overrides for `tree-hugger`
already exist at `Cargo.toml:121` and `:137`.

**R13. One index answers "who sees this file's bytes?", and the planner uses it too.**
`git_inputs/source_text.rs` adds `SourceTextIndex`, built from a `RouteIndex` and
the `RustSourceFacts` of every `.rs` file at the commit. `observers(path)` returns
the package, the gate group, the reading file and line, and one of:

| Use | Counts for |
|---|---|
| Embedded in shipped code | Every gate of the embedding package and of packages whose closure contains it |
| Embedded in a test | Test and lint gates of that package |
| Read by a build script | Every gate of the owning package and of packages whose closure contains it |
| Read by code the package's tests compile | Test gates of that package |
| Location (R6) or shadowed macro (R14) | Every gate |

*Evidence:* spec, "must share both the normalization and the rules for when raw
bytes matter".

**R14. A normalized standard macro name is checked across the workspace.**
A file is raw when a name in its `assumed_macros` is exported by any workspace
crate through `#[macro_export]` or defined in a file of the same package. External
crates imported by glob are trusted.
*Evidence:* tracked Rust defines none of the listed names. The external crates
globbed today are `rayon`, `proptest`, `ratatui`, `windows_sys` and
`tracing_subscriber`. A search of their registry sources found no
`macro_rules!` with a listed name.

**R15. Where a read reaches.**
A literal path covers that file, and as a directory everything below it, including
a single top-level directory such as `src`. An open read (R9) covers the whole
package directory for a manifest root, and the whole repository for a repository
root or a climb above the package. One helper has a fixed meaning:
`collect_test_sources(root)` reads `root/tests`.
*Evidence:* `tools/test-toolkit/src/test_layout.rs:31`, used by the `test_layout.rs` gate of about 20 packages.

**R16. A read in shipped library code belongs to its own package's tests only.**
The one workspace library that finds its own root and reads Rust source is
`tools/test-toolkit/src/archive_guard.rs`, and only `test-toolkit`'s own tests call
it. A new L1 audit fails when another library file outside test code gains an
open read without a declaration.

**R17. Dynamic paths are declared with a new key, `source-readers`.**

```toml
[package.metadata.ci.tests]
source-readers = [
    { file = "tests/l1/spawn_site_guard.rs", reads = ["darkmatter/cli/src", "darkmatter/lib/src"] },
    { file = "tests/common/mod.rs", reads = [] },
]
```

`file` is relative to the package and must be an existing `.rs` file. `reads` are
normalized repository paths of existing files or directories. An entry replaces the
*open* reads of that file; literal reads still count. A repeated `file`, an unknown
key, or a missing path is refused. `source-inputs` keeps its meaning.
*Evidence:* `source-inputs` names a file whose edits run its readers on every
change, which is a different promise. `CI_TEST_FIELDS` (`ci-planner/lib/src/tables.rs:53`)
must list the new key.

**R18. How a Rust file is hashed.**
The line is `<mode> rust <digest>\t<quoted path>`. It keeps
`<mode> blob <object id>\t<quoted path>` for a file without a digest, for a file an
observer of that gate sees, for a symlink, and for every file that is not Rust.
Observed Rust files outside the closure are added as raw lines. In `whole_paths`,
paths named by selected tests are raw, and dependents' closures of a `check` cell
follow the ordinary rule. `path_identity` (maintenance suites) stays raw, because
its paths are declared as files.

**R19. Version numbers.** `DOMAIN` becomes `gate-input/v3`, `IDENTITY_ALGORITHM`
becomes 3, and `scripts/ci/gate-input-policy.json` says `"identity_algorithm": 3`.
The policy's `schema_version` stays 2: its shape is unchanged. The pinned CI
planner and evidence client move at their next ordinary release; until then the
two sides refuse each other's results and work runs. That loss is expected once.

**R20. Facts are cached per blob, in memory and in one local file.**
The memory map is process-wide, like `facts_cache()` in `routes/index.rs`. The file
is `<git common dir>/biscuit/rust-source-facts.jsonl`: a header line with the format
version, `NORMALIZATION_VERSION`, the grammar identity, the entry count and the
SHA-256 of the rest, then one JSON line per blob. It is written to a temporary file
in the same directory and renamed. Concurrent writers may lose entries, never
corrupt them. Above 50,000 entries, those the current process did not use are
dropped. It is not read or written when `CI` is set or
`BISCUIT_RUST_FACTS_CACHE=off`. It never stores raw-versus-normalized decisions.
*Evidence:* the spike measured 5.384 s cold, 0.337 s for an unseen head and 0.010 s
warm. The Git directory is shared by every worktree and is keyed by the same
blob IDs. A file on disk therefore never supports a CI decision.

**R21. A package that cannot be read well enough stays raw.**
When `RouteIndex` reports a `workspace_problem`, or a package has an incomplete
target or malformed declarations, all Rust files in that package's identity use
object IDs.

### Wave 1

- [ ] **Add dependency** — R12, with entries in `docs/dependencies.md` and
      `evidence-client/docs/dependencies.md`
- [ ] **Declare readers** — parse `source-readers` in `routes/manifest.rs` and validate it in
      `ci-planner/lib/src/policy/package.rs`, with the S2 matrix tests
    - Add the key to `CI_TEST_FIELDS` and to `docs/cicd/test-inputs.md`.

### Wave 2 (after wave 1)

- [ ] **Facts cache** — `git_inputs/rust_facts.rs` (memory, `describe_all` batches) and
      `rust_facts/store.rs` (R20), with the S3 matrix tests
    - Test two concurrent writers, a truncated file, a wrong checksum, a wrong
      version, a read-only directory, and `CI=1`.
    - `GixObjects` gains a method returning its common directory; `GitObjects`
      implementations without one use memory only.
- [ ] **Reader index** — `git_inputs/source_text.rs` with R13 to R16
    - Depends on `RouteIndex` for which targets compile the reading file.

### Wave 3 (after wave 2)

- [ ] **Identity three** — implement R18, R19 and R21 in `identity.rs` and `policy.rs`
    - Update `input_identity.rs:46` and `robustness.rs:1948-1951`, adding an
      "algorithm 2" refusal row (S1).
    - Add one test asserting the pair `(NORMALIZATION_VERSION, IDENTITY_ALGORITHM) == (1, 3)`.
    - Keep `identity/v1.rs` and stored fixtures unchanged. Never rewrite a stored result.
- [ ] **Audit declarations** — add `source-readers` entries to the packages with open reads
    - Known repository-root scanners: `change-detection`, `ci-planner`, `claudine-cli`,
      `claudine-gen`, `darkmatter-cli`, `darkmatter`, `evidence-client`, `messenger`,
      `schematic-gen`, `repo-deps`, `simplified-schema`, `sniff`, `test-toolkit`,
      `tree-hugger`. Package-root scanners are the `path_lookup_guard.rs` users and
      the shared `tests/common` helpers of `claudine-cli`, `darkmatter-cli` and `sniff-cli`.
    - For each file, declare the directories its code opens. Declare `[]` where it
      opens no `.rs` file. Leave a true whole-repository scan undeclared.
    - Build scripts: `ci-planner/lib/build.rs` (its `DIRECTORIES` and `FILES`),
      `darkmatter/lib/build.rs`, `playa/lib/build.rs`, `claudine/lib/build.rs`.

### Wave 4 — checkpoint

- [ ] **Reader audit** — L1 workspace tests: every declaration's file still has an open read,
      and R16 holds
- [ ] **Stale refusal** — L1 tests with temporary repositories: each executable control, a shipped
      embed, a build script, a shadowed macro, an unresolved reader and an outside-package
      reader changes the identity; a plain reformat does not
- [ ] **Cache parity** — assert identical identities with the file absent, warm, damaged and off
- [ ] **Measure cost** — run once, on one host, in release:
      `spikes/baseline_v2.py` over the five commits ending at `1c537b5e7f`
    - Update the script for `gate-input/v3` where it checks the version.
    - Record first-pass and repeat time, distinct blobs parsed and cache hits, for a
      cold file, a warm file and no file. Baseline: 4.718 s, then 1.770 s.
    - Warm first pass of at most 9.4 s: keep R20 as built.
    - Warm first pass above 9.4 s: also store each root tree's `SourceTextIndex` in the
      cache file, keyed by tree ID, repeat the measurement once, and record it.
    - Cold time is recorded and changes nothing: it is paid once per host and version.
- [ ] **Phase gate** — `just test` and `just lint` in `evidence-client/`, `ci-planner/` and
      `tree-hugger/`; all pass

## Phase 3 — Exclude formatting from the plan

Area: `ci-planner`.

### Rules for this phase

**R22. The filter runs once, before anything reads the change list.**
In `selection/scope.rs`, `select_group` removes formatting-only files before
`source_paths_by_package`, `suite_owner_paths`, `compiled`, and dependents. A file is
formatting-only when it is `.rs`, modified at the same path and mode, both digests
exist and are equal, and it has no location or shadowed-macro observer (R6, R14).
Additions, deletions, renames and mode changes are never removed.

**R23. When it applies.** Every event whose comparison has both trees available and
no `unlisted_change`, post-merge anchor diffs included. Full-scope and release
plans are unaffected. When a tree is unavailable, ordinary scope applies and a
diagnostic says why.

**R24. Which text readers are looked for.** The search covers formatting-only
files, and files with both a formatting-only region and a meaningful one. A file
with only meaningful edits keeps today's rule, where another package's readers
run through `source-inputs`.
*Evidence:* the spec says "include mixed edits". `docs/cicd/test-inputs.md` measured
1,875 source paths named by other packages' tests, and records why ordinary source
edits do not run them.

**R25. How a reader is scheduled.** `SourceTextIndex` says which packages read the
file, from both snapshots. Then:

| Reader | Selection |
|---|---|
| Build script, or shipped embed | Ordinary scope of that package, dependents included |
| Test function in L1 | That test, through the existing `references` path |
| Helper in a binary whose tests are all L1 | That whole binary |
| Test function outside L1, or a helper compiled into a binary with non-L1 tests | Ordinary scope of the package |
| Reading file whose binaries are unknown | Ordinary scope of the package |

`scan.rs` gains a text mode that accepts a bare root and a single top-level
directory. It only narrows to a unit. A reader the index reports and the scan does
not find takes the whole-binary row, so an identity is never raw while its test
goes unscheduled.

**R26. The archive-path guard runs only for formatting it could notice.** A
formatting-only file triggers it when its text contains `CARGO_MANIFEST_DIR` or
`CARGO_BIN_EXE_`, and otherwise does not. Maintenance suites keep their declared
triggers, formatting included, because those paths are declared as files.
*Evidence:* the guard's lexer (`tokenize` in `tools/test-toolkit/src/archive_guard.rs`)
drops comments and layout and matches token sequences around those two names, so
only an optional comma beside one can alter its verdict. Its other check reads string
literals, which normalization never touches. Without this rule every reformatted
file would add a lint cell, against the spec's "zero" requirement.
`tests/archive_path_guard.rs` is therefore declared `reads = []` under R17.

**R27. The report is a diagnostic, not a plan field.** The planner writes
`formatting only: <path>` per file and one summary line to stderr. The plan schema
does not change. `just test-evidence` prints the count, and the files with `--verbose`.

### Wave 1

- [ ] **Formatting filter** — R22 and R23, using `self.tree(..)` and the shared facts
    - `lib/build.rs` already hashes `evidence-client/lib/src/git_inputs` and
      `tree-hugger/lib/src`; add `biscuit-hash/lib/src/blake.rs` to `FILES`.
- [ ] **Text scan** — add the text mode to `inputs/scan.rs`
    - The default mode must stay byte-identical: `just reference-replay` proves it.

### Wave 2 (after wave 1)

- [ ] **Schedule readers** — R24 to R26 in `scope.rs`, `selection/changes.rs` and `inputs.rs`
- [ ] **Mixed files** — teach `selection/test_code.rs` and `test_code/shipped.rs` to skip a change whose
      classes are `[Formatting]`, and to widen on `unexplained` with that reason
- [ ] **Report lines** — R27 in the planner and `just/ci-local.just`

### Wave 3 — checkpoint

- [ ] **Acceptance tests** — L1 tests in `ci-planner/lib/tests/l1/formatting.rs`, one per case:
    - a supported formatter diff plans zero cells, and evidence from before it is reused;
    - a reformatted file naming `CARGO_MANIFEST_DIR` triggers only the archive-path guard;
    - two functions, one body edited, equals the body edit alone;
    - a formatted file read by a scanning test selects only that test, and the old pass
      does not satisfy it;
    - a meaningful edit in one package with a formatted file read by another keeps both;
    - build script, shipped embed, shadowed macro, column shift and unresolved reader keep
      their coverage;
    - the four controls of `spikes/formatting_probe.py` pass through selection and evidence;
    - enum variant reorder keeps ordinary scope and names the file;
    - LF and CRLF checkouts plan alike.
- [ ] **Replay checks** — `just example-replay` and `just reference-replay` in `ci-planner/`
    - The example has no formatting-only shipped file, so its case must not change
      except for identities.
- [ ] **Phase gate** — `just test` and `just lint` in `ci-planner/`, `evidence-client/`,
      `tools/test-toolkit/`, and `just test repo-deps` from the root; all pass

## Phase 4 — Classify visibility, attributes and member order

Areas: `tree-hugger`, `darkmatter`, `claudine`.

### Rules for this phase

**R28. `ChangeClass` gains `Visibility` and `Attributes`, for Rust.**
Report order is `signature`, `visibility`, `attributes`, `body`, `docs`,
`formatting`. `DeclarationFacts` gains a fingerprint for each, and `header` no longer
contains them. `COMPARISON_REVISION` goes from 2 to 3. Derives are attributes;
`#[doc]` stays `docs`. Other languages keep modifiers and decorators in `signature`,
because the spec defines the split for Rust.

**R29. Pairing ignores the split.** `match_declarations` pairs on header, visibility,
attributes and body together first, then on header alone.

**R30. Reordered members are a `body` edit of the type.** After pairing, a struct, enum
or union whose surviving fields or variants appear in another relative order gets
`Body`. Adding or removing a member alone does not. Methods in an `impl` and items in a
trait are not compared for order.

**R31. "Did the interface change?" accepts all three classes.** Add
`ChangeClass::is_interface()`, true for `Signature`, `Visibility` and `Attributes`. Use it
at `blast_radius/repository/code.rs:880` and `:921`, and at
`darkmatter/lib/src/blast_radius/brackets.rs:948`.

**R32. Versions.** `BLAST_REPORT_SCHEMA_VERSION` (`tree-hugger/cli/src/blast_radius.rs:36`)
goes from 2 to 3. Darkmatter's `REPORT_VERSION` goes from 1 to 2. Neither keeps a
compatibility layer. `ClassArg` gains `visibility` and `attributes`.

### Wave 1

- [ ] **Split classes** — R28 and R29 in `change/{facts,matching,compare}.rs` and
      `cache/storage/comparison.rs`
- [ ] **Member order** — R30 in `change/compare.rs`

### Wave 2 (after wave 1; the tasks touch different packages)

- [ ] **Hug report** — R31 and R32 in `tree-hugger`: `cli/src/{main,blast_radius,changed,change_selection}.rs`
    - Update version tests at `cli/tests/changed/blast_radius.rs:109` and `:2383`, and the docs at
      `docs/blast-radius.md:1664` and `:1727`.
    - Release note: `--class signature` lists fewer entries, with a before/after example.
- [ ] **Darkmatter report** — R31 and R32 in `lib/src/blast_radius/{report,brackets}.rs`
    - Update `lib/tests/l1/blast_radius_report.rs:316` and rename its version-1 tests.
    - Update the help text "version 1" at
      `claudine/cli/src/commands/blast_radius/mod.rs:47`. `SLICE_PLAN_VERSION` stays. No
      prompt under `prompts/` or `.claudine/` reads the classes, so none changes.

### Wave 3 — checkpoint

- [ ] **Class tests** — a private function made public, and an added attribute, each get their own
      class and still set `interface_changed`; two swapped variants report the enum; swapped
      methods report nothing; a moved method is not confused with a same-named one
- [ ] **Phase gate** — `just test` and `just lint` in `tree-hugger/`, `darkmatter/`, `claudine/`,
      `change-detection/` and `ci-planner/`; `just test-l2` in `darkmatter/` and `claudine/`

## Phase 5 — Follow uses across packages

Areas: `tree-hugger`, `ci-planner`.

### Rules for this phase

**R33. `SnapshotRequest` takes packages, and one search serves both forms.**
`directory` is replaced by `packages: &[SnapshotPackage]`, each with a `directory` and a
role of `Changed` or `Dependent`, and `deadline: Option<Instant>` is added. The caller lists
the packages; `snapshot` discovers none. It captures each with
`PackageInventory::capture_committed`, links them with `inventory_edges`, and walks them
with `evidence::walk`, as `repository/code.rs` does. A one-package request must give today's
results.

**R34. Report shape.** `SnapshotTest` gains `package`. `SnapshotChange` gains
`package`, `symbol_kind`, `visibility`, `classes`, `base` and `head` locations, and a
reference path per test. `SnapshotReport` gains one row per package:
`searched`, `unfinished` (deadline) or `failed` with a reason. "Unfinished" and "searched,
no tests" are never the same value. Tests that exist only at the base are marked removed.

**R35. Implicit dispatch is always uncertain.** A new `Uncertainty::ImplicitDispatch` is set
on every change to a trait, a trait item, an `impl Trait for Type` block, or a method in one,
whatever callers were found. No operator or generic edge is resolved.
*Evidence:* Tree-sitter gives no types, so `a == b` cannot be tied to one
`PartialEq` implementation. [Spike 5](spikes/cross-package-resolution.md) found six
silent misses, and its trait guard reduced them to zero.

**R36. Uncertainty stays local.** It applies to the changed package and to the listed
dependents that reach it through dependency edges. A package without such an edge keeps
precise findings.

**R37. `hug` gains no cross-package flag.** `hug blast-radius` stays within one package,
as its scope line says. `repository_facts` remains the checkout-based form.

### Wave 1

- [ ] **Extend request** — R33 and R34 in `blast_radius/snapshot.rs`
    - Share the inventory and walk assembly with `repository/code.rs` through one internal
      function. Both sides read only the two `SnapshotView`s and use `CachePolicy::Disabled`.
    - Check the deadline between packages and between walk levels.
- [ ] **Mark dispatch** — R35 in `snapshot.rs` and `repository/code.rs`

### Wave 2 (after wave 1)

- [ ] **Adapt planner** — `selection/test_code.rs` passes one `Changed` package and keeps its
      behavior; `ImplicitDispatch` widens like the other uncertainties
- [ ] **Port fixtures** — turn both variants of `spikes/cross_observe.py` into L1 fixtures in
      `tree-hugger/lib/tests/l1/snapshot_packages.rs`
    - Assert that the qualified calls are found *and* that the uncertainty remains.

### Wave 3 — checkpoint

- [ ] **Downstream tests** — a private helper behind a public method reaches a test in another
      package with its path; a signature change adds the compatibility risk; a removed variant
      keeps its former consumers; a cycle of packages terminates; a deadline yields `unfinished`
- [ ] **Agreement test** — library, `hug blast-radius --base` and the planner report the same
      findings for one package at depth 3 on one committed snapshot
- [ ] **Phase gate** — `just test` and `just lint` in `tree-hugger/`, `ci-planner/`, `darkmatter/`

## Phase 6 — Report candidate tests in dependent packages

Areas: `ci-planner`, `scripts` (`repo-deps`).

### Rules for this phase

**R38. The searched set** is each package in the plan's `source_packages` plus every
workspace package that depends on it, directly or not, dev-dependencies included. Changed
packages come first, then dependents by distance, then by name, inside one 120-second
budget.

**R39. Candidate document version 2.** Each `packages[]` entry has `package`, `role`
(`changed` or `dependent`), and either `unavailable` or the rest: `binaries`,
`search_limits`, `changes` and `tiers`. `changes[]` holds `symbol`, `kind`, `classes`, `path`,
`line`, `direct` (selectors named by the search) and `widened` (reasons). `tiers[]` keeps its
version-1 members. A dependent the plan has no cell for has `environments: []`.
`CANDIDATE_VERSION` and `CANDIDATE_SCHEMA_VERSION` both become 2, and version 1 is refused.

**R40. Widening.** For the changed package, today's rules stand. In a dependent, a named test
is proposed alone; `ImplicitDispatch`, an uncertain caller, a depth limit or a search limit that
touches it proposes the package's whole tiers. Zero tests with no uncertainty proposes nothing
for a dependent and says so. The reason names the declaration that caused it.

**R41. Comparison.** `ci-rollup` compares by package, target, test and environment. A failed
test outside the proposal is a possible miss, in a dependent too. A proposed test without a
result is a new state, `unobserved`, counted apart from both hits and misses.
`LEDGER_SCHEMA_VERSION` stays 1.

**R42. The plan never changes.** `candidate_selection` runs after the plan is final and
returns only its own document.

### Wave 1

- [ ] **Write version 2** — R38 to R40 in `selection/test_code/shipped.rs`
- [ ] **Read version 2** — R39 and R41 in `scripts/ci-rollup-candidates.rs`, with the S4 matrix tests
    - The shared fixture `scripts/ci/fixtures/candidate-selection/candidate-selection.json` is the
      contract between the two tasks. Write it first; both tasks test against it.

### Wave 2 — checkpoint

- [ ] **Combination tests** — in `ci-planner/lib/tests/l1/candidates.rs`:
    - a known caller with unresolved dispatch, and with a depth limit;
    - an explicit `cmp` call beside operator-driven tests, showing reached and widened tests;
    - an uncertain edit, its dependent and an unrelated package: only the first two widen;
    - the plan is byte-identical with and without the document.
- [ ] **Mirror check** — update version mentions in `ci.yml`, `.github/ci/README.md`,
      `docs/topics/ci-cd.md` and `tools/test-toolkit/tests/ci_workflow_contracts.rs`
- [ ] **Phase gate** — `just test` and `just lint` in `ci-planner/` and `tools/test-toolkit/`;
      `just test repo-deps` from the root

## Phase 7 — Replay, document and validate

### Rules for this phase

**R43. The replay sample is fixed.** Run locally, on one machine, in release:

1. `58534ef5a..23bf50dd0`, the recorded example;
2. commit `5a62dca7d` against its first parent, a known silent gap;
3. the two newest first-parent merges on `main` with one to three changed shipped `.rs` files;
4. the two newest with at least 16 changed `.rs` files that include a package with one to
   three changed shipped files;
5. the formatting-only and mixed fixtures of Phase 3;
6. in a temporary shared clone, `apply_edit_set` in
   `biscuit-file/lib/src/yaml/analyze/edit_set.rs` returning its source text unchanged, as in
   [the downstream example](spikes/downstream-examples.md).

**R44. What each replay records:** package and symbol changes, tests, binaries, tiers and
compile checks that the proposal omits, savings already given by test-only narrowing (listed
separately), analysis time, fallback reasons, and failures outside the proposal. Sample 6 also
runs the full L1 suites of `darkmatter` and `content-policy` and compares the failures.

**R45. Elapsed time comes from existing data** in
`.claude/skills/rust-devops/ci-duration.md`. Estimates are labeled, with the sample size. No
CI run is started for this plan, and test counts are not turned into cost.

**R46. An unexplained miss is recorded and stays advisory.** It becomes a regression fixture in
`candidates.rs` with the reason. Replaying historical CI failures belongs to a later
enforcement proposal, as the spec says.

### Wave 1 (tasks are independent)

- [ ] **Run replays** — R43 to R46; write `replay-results.md` in this spec's directory
- [ ] **Tree Hugger docs** — `docs/blast-radius.md`, `docs/symbol-reports/changed-files.md`,
      `docs/repository-facts.md`, `docs/input-reads.md`, `docs/release-notes.md`, and
      `.claude/skills/tree-hugger/cli-architecture.md:611`
- [ ] **Evidence docs** — `evidence-client/docs/input-identity.md` (line format, readers, cache,
      `BISCUIT_RUST_FACTS_CACHE`), its `dependencies.md`, `docs/dependencies.md`, and
      `.claude/skills/rust-devops/ci-cd.md:1681` and `:1701`
- [ ] **Planner docs** — `docs/cicd/test-inputs.md` (formatting-only edits, text readers,
      `source-readers`) and `ci-planner/docs/operations.md`
    - In `operations.md`, describe version 2 and correct the three questions: under
      `2026-12-26-test-once` a merge does not rerun omitted tests, so the gap applies to
      every system, not only macOS.
- [ ] **Version docs** — `docs/cicd/schema-versions.md`: gate-input identity 3, blast-radius report 3,
      Darkmatter repository report 2, candidate document 2
    - This file has uncommitted edits from `2026-12-26-test-once`. Add to them.
- [ ] **Darkmatter docs** — `darkmatter/docs/topics/blast-radius-report.md`; mark the prompt options
      **planned**

### Wave 2 (after wave 1) — final validation

- [ ] **Version sweep** — search the repository for `gate-input/v2`, `identity_algorithm` 2,
      candidate version 1 and report version 2; only history and frozen fixtures remain
- [ ] **Skills publish** — run `just publish-skills` when a file under `docs/use-skills/` changed
- [ ] **Cross-platform check** — run the `tree-hugger`, `evidence-client` and `ci-planner` L1 suites on
      the Linux and Windows hosts the `os` skill lists, with `BatchMode=yes`
    - The cache rename, path quoting and CRLF tests are the ones that differ by system.
    - An unreachable host is recorded as not run, with the command to run it.
- [ ] **Full suites** — run every command in item 10 of the Definition of Done; all pass
- [ ] **Done audit** — list items 1 to 10 in `implementation-log.md`, each with the test or
      command that proves it

## For the review after the final phase

Nothing here blocks a phase. Each item is built and can be judged from its record.

- The known macro and attribute lists (R4, R5) and what the 300-file sample still rejects.
- The `source-readers` declarations, and packages left as whole-repository readers.
- The measured cost of identity algorithm 3, and the one-time loss of reuse until the pinned
  CI clients are released.
- The replay results, and any miss recorded under R46.
