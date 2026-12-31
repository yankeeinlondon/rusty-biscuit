## Overview

The sniff library detects system information across four plan-driven domains (OS, hardware, network, filesystem) plus two standalone APIs (programs, services). Every subsection has its own cost profile -- some operations complete in under 10ms while others require seconds of I/O or network access. The library's architecture gives callers three distinct ways to interact with it, arranged from simplest to most flexible, so that every caller gets exactly the data they need without paying for operations they don't.

## Three API Tiers

### Tier 1: Convenience (`detect()`)

A single function call that returns everything at default detail levels. This is the right choice when you want comprehensive system context and don't mind the latency.

```rust
use sniff::detect;

let result = detect()?;
// result.os, result.hardware, result.network, result.filesystem
```

Under the hood, `detect()` builds a `SniffConfig::default()`, converts it into a `DetectionPlan`, and delegates to `detect_with_plan`. The net effect is the same as `DetectionPlan::default()`: all four domains at full detail.

### Tier 2: Plan-Based (`detect_with_plan(DetectionPlan)`)

When you know which domains you need and at what detail level, build a plan. Each domain can be included at a specific detail level or excluded entirely. The plan is also serializable, so callers can accept it as JSON configuration.

```rust
use sniff::{detect_with_plan, request::*};

let plan = DetectionPlan::new()
    .os(OsRequest::summary())
    .hardware(HardwareRequest::summary())
    .without_network()
    .filesystem(
        FilesystemRequest::new()
            .git(GitRequest::summary())
            .repo(RepoRequest::structure())
            .without_docs()
    );

let result = detect_with_plan(plan)?;
```

### Tier 3: Module-Level Functions

For callers who want to compose their own detection pipeline -- calling specific modules directly, combining results manually, or integrating a single detection domain into a larger workflow.

```rust
use sniff::os::detect_os_with_request;
use sniff::hardware::detect_hardware_summary;
use sniff::filesystem::git::{GitRepo, detect_git_with_request};
use sniff::filesystem::repo::detect_repo_structure;
use sniff::request::*;

// Pick exactly what you need
let os = detect_os_with_request(&OsRequest::summary())?;
let hw = detect_hardware_summary()?;
let git = detect_git_with_request(path, &GitRequest::full().commit_count(5))?;
let repo = detect_repo_structure(path)?;
```

This tier is how downstream libraries like darkmatter compose context without pulling in the full `SniffResult` structure.

## Detection Domains and Cost Model

Every subsection has a real-world cost. The table below captures approximate latencies and whether each subsection is included in the default plan. Callers should use this to decide which detail level to request.

| Domain | Subsection | Approx. Cost | Default |
|--------|-----------|:------------:|:-------:|
| **OS** | Core identity (type, name, version, kernel, hostname) | <10ms | Yes |
| **OS** | Package managers | 50-500ms (Linux) | Yes |
| **OS** | Locale | <5ms | Yes |
| **OS** | Timezone + DST + UTC offset | <5ms | Yes |
| **OS** | NTP synchronization status | bounded at 3s; network round trip on macOS only | **No** (opt in via `OsRequest`) |
| **Hardware** | CPU + Memory | <50ms | Yes |
| **Hardware** | Storage devices | ~50ms | Yes |
| **Hardware** | GPU detection | ~50ms | Yes |
| **Hardware** | Audio devices | ~1.5s (macOS CoreAudio) | Yes |
| **Network** | Local interfaces | <10ms | Yes |
| **Network** | WAN IP (HTTP call, TTL-cached) | 500ms-2s cold, <1ms warm | Yes |
| **Filesystem** | Git identity (root, branch, HEAD, worktree flag, org/repo) | <10ms | No (use `GitRequest::identity()`) |
| **Filesystem** | Git summary (branch + dirty flag) | <50ms | Yes |
| **Filesystem** | Git file changes (paths + line stats) | 50-500ms | Yes |
| **Filesystem** | Git file diffs (full unified diffs) | 100ms-1s | No (deep only) |
| **Filesystem** | Git remote refresh (branches, behind, containment) | 1-5s (network) | No |
| **Filesystem** | Repo structure (workspace tools + package list) | <100ms | Yes |
| **Filesystem** | Repo full (per-package languages, frameworks) | 200ms-5s | Yes |
| **Filesystem** | File inventory (classification + languages) | 50-500ms | Yes |
| **Filesystem** | EditorConfig | <10ms | Yes |
| **Filesystem** | Markdown documents | 50-200ms | Yes |
| **Programs** | All 10 categories (parallel, shared executable index) | 200-800ms | Separate API |
| **Services** | Init system detection + service list | 50-200ms | Separate API |

Two of these costs are paid per process and do not shrink with reuse inside one run. On macOS the
first CoreAudio call initializes the audio HAL for the process, and that setup is serialized across
processes: on a development Mac with seven third-party HAL plug-ins, one process took about 1 s,
three started together about 2.4 s each, and six about 4.6 s each. The WAN IP lookup is bounded at
2 s per endpoint and tries up to two, so an unreachable pair costs up to 4 s. A caller (or a test)
that does not read audio devices or the WAN address should leave them out of the request
(`.include_audio(false)` or `HardwareRequest::summary()`; `NetworkRequest::interfaces_only()`).

Programs and Services are not part of `DetectionPlan` because they have no dependency on the filesystem base directory and their results are system-global rather than project-scoped. They are accessed through `ProgramsInfo::detect()` and `ServiceManager::detect()` respectively.

## Request Types

Each detection domain has a dedicated request type with named constructors for common presets and builder methods for fine-tuning individual flags.

### OsRequest

| Constructor | What it includes |
|------------|-----------------|
| `summary()` | Core identity only: OS type, name, version, kernel, hostname |
| `full()` | Everything: adds package managers, locale, timezone/NTP |

`DetectionPlan::default()` is "all domains at safe defaults", **not** every domain at `full()`: it
builds its OS request as `OsRequest::full().include_ntp_status(false)`, so Tier-1 `detect()`
initiates no implicit network probe. `OsRequest::full()` itself is unchanged — an explicit caller
still gets NTP. Every NTP probe is bounded at 3 seconds (`process::timeouts::NTP`); only the macOS
`sntp` path actually contacts a time server, while Linux `timedatectl` and Windows `w32tm` report
local daemon state.

### HardwareRequest

| Constructor | What it includes |
|------------|-----------------|
| `summary()` | CPU and memory only (~1.5s savings on macOS by skipping audio) |
| `full()` | Everything: adds storage, GPU, audio devices |

### NetworkRequest

| Constructor | What it includes |
|------------|-----------------|
| `interfaces_only()` | Local interfaces. No external HTTP call |
| `full()` | Adds WAN IP lookup via external service (TTL-cached) |

WAN IP results are cached per run; call `.force_refresh(true)` to bypass the cache and issue a fresh HTTP lookup.

### GitRequest

| Constructor | What it includes |
|------------|-----------------|
| `identity()` | Repo root, current branch, HEAD id, worktree flag, base repo root, and org/repo from the preferred remote. **No working-tree status walk**, no commits, no branches, no remotes, no config. This is the cheapest git request level and the new floor below `minimal()`/`summary()`. |
| `summary()` | Repo root, current branch, and a dirty yes/no flag. No per-category counts, no commits, no file details, no worktrees. **Currently byte-identical to `minimal()`** |
| `minimal()` | Same field set as `summary()` (repo root, branch, dirty flag) |
| `full()` | 10 commits, per-file change stats (paths + line counts), worktrees. No unified diff payloads, no network |
| `deep()` | Everything in `full()` plus full unified diffs for dirty and untracked files, remote tracking refresh, remote branch details, and per-commit remote containment |

All constructors return a builder, so you can further adjust with methods like `.commit_count(5)`, `.include_worktrees(false)`, `.include_file_diffs(true)`, or `.refresh_remote_tracking(false)`.

Every request starts by finding the repository that contains the directory, searching upward the way
`git` does. Only an upward search that finds nothing means "not a repository" (`Ok(None)`). A
repository that cannot be opened (untrusted ownership, permissions, I/O, corruption) is a
`SniffError::Git` error. So is a `.git` *file* between the directory and the repository found that
points at no repository: `git` refuses such a directory, and reporting the enclosing repository
instead would let a caller that limits writes to the repository root write outside the broken
checkout. For example, with `outer/` a repository and `outer/inner/.git` reading
`gitdir: /missing`, discovery from `outer/inner` fails rather than returning `outer/`. A `.git`
*directory* that is not a repository is skipped, as `git` skips it.

### RepoRequest

| Constructor | What it includes |
|------------|-----------------|
| `structure()` | Workspace topology and minimum package identity only |
| `focused(details)` | Structure plus selected package managers, dependencies, or test runners |
| `full()` | Per-package language scanning, framework detection, file associations |

`structure()` leaves package managers, dependencies, test runners, features, languages, frameworks,
and file lists empty. Callers that need only one manifest-backed fact can use
`RepoRequest::focused(RepoDetailRequest::…)` without enabling the inventory-backed work in `full()`.

Lockfile corroboration is a separate switch: `full()` enables it, `structure()` and `focused(..)`
disable it, and `with_lockfile_provenance(bool)` overrides any tier. A serialized request without
the `lockfile_provenance` field keeps the legacy behavior and corroborates. See
[Lockfile Corroboration](#lockfile-corroboration).

### FilesystemRequest

Composes sub-requests for git, repo, file inventory, formatting, and document discovery. Each sub-domain can be individually included or excluded.

```rust
let fs_request = FilesystemRequest::new()
    .git(GitRequest::full().commit_count(5))
    .repo(RepoRequest::structure())
    .without_file_inventory()
    .without_docs();
```

## Shared-Work Architecture

Several detection paths would naturally duplicate expensive I/O if implemented naively. The library
avoids this under one governing rule: **observe once, project many times**. A request acquires each
expensive host fact once, retains only the compact evidence that request needs, and projects its
public results from that evidence. Reusable state is scoped to the request and never outlives it —
the WAN IP TTL cache is the sole documented exception. The CLI is a renderer; it never rediscovers
host or repository state.

### Top-Level Domain Concurrency

`detect_with_plan` runs the four top-level domains (OS, hardware, network, filesystem) concurrently using `std::thread::scope`. Each domain has its own scoped thread with a tracing span, and the results are joined before assembling the final `SniffResult`. Domains are independent and have no shared state, so there is no ordering constraint.

### Staged Filesystem Detection

Within the filesystem domain, `detect_filesystem_with_request` runs a **concurrent prelude** followed by a **sequential reuse phase**, so the working tree is walked at most once and every later stage projects off pre-computed inputs.

**Concurrent prelude** (`std::thread::scope`): up to three workers run in parallel, gated by the request —

1. **Git** (`detect_git_with_request`): discovers the repo root, used to retarget the repo/inventory/docs stages at the actual repo rather than the caller's cwd.
2. **Formatting** (`detect_formatting`): cheap EditorConfig lookup.
3. **Shared filesystem view** (`build_filesystem_system_view`): a single `ignore`-based parallel directory walk that collects exactly what the request needs — manifests, file inventory, and/or docs — selected by `SharedWalkOptions`.

**Sequential reuse phase** (after the prelude joins):

4. **Repo** (`detect_repo_inner_with_shared`): consumes the shared view's manifest index and inventory, so it never re-walks the tree.
5. **File inventory + languages**: reuses the shared view's inventory directly, or projects a package-scoped slice from it (`filter_inventory`) with sibling-package exclusions; falls back to a fresh `scan_file_inventory*` only when no shared inventory was collected.
6. **Docs**: reuses the shared view's markdown set and enriches it with package assignment from the repo stage.

The shared view is itself internally parallel: one `ignore::WalkBuilder::build_parallel()` pass produces manifests, file classifications, and docs together, with per-worker buffers flushed into a shared accumulator on drop.

### Request-Scoped Observation Index

`FilesystemSystemView` is the request-scoped observation index. A **full** repo detection observes
the tree **once** and projects everything from that one pass. `SharedWalkOptions` gates what the
index retains: the manifest index, the unfiltered manifest directories, nested-workspace markers,
the capped inventory, and Markdown metadata. It never retains `DirEntry` values or file bodies, and
there is no process-global cache.

Both full routes share it. Standalone `detect_repo`/`detect_repo_with_inventory` and integrated
`WalkScope::Repository` build the same index and return equivalent results; `RepoEvidence::from_view`
is the only constructor from a walk, so the evidence and the root it came from cannot drift apart.
Before this, standalone detection walked the tree **three** times (manifest index, nested markers,
inventory) and the integrated route walked twice.

`manifest_dirs` and `manifest_index` are deliberately different collections. `ManifestIndex` drops
generated and fixture manifests because they are not discovery boundaries, but membership **globs**
resolve a boundary by marker presence alone and never applied that exclusion — so globs consume the
unfiltered `manifest_dirs`. Routing them through the filtered index would silently drop a member
whose manifest is marked auto-generated, and only in full mode, making structure and full disagree.

Evidence **presence is proof; absence is not.** Because the index omits generated and fixture
manifests, an empty evidence set means "nothing observed", never "no manifest exists". A
probe-skipping fast path is sound only for kinds known *present*.

Specialized fallback walks are named by their own counters (`filesystem.repo.nested_marker_walks`,
`filesystem.repo.membership_glob_walks`) rather than hidden inside `filesystem.io.read_dirs`, which
five unrelated detectors share.

### Structure-Only Contract

`detect_repo_structure` skips the manifest index entirely (`detection.rs` builds it only when
`!structure_only`), since it only needs workspace-declared package lists. In exchange it pays a
nested-marker fallback walk (`filesystem.repo.nested_marker_walks: 1`) that full detection avoids by
reusing the observation index — which is why structure mode is not simply "full minus work".

Structure mode keeps the smallest evidence set on purpose: it consumes no index, inventory, or docs,
so building the observation index for it would classify every file for evidence it then discards.

`RepoRequest::structure()` stops after membership and minimum package identity. Package managers,
dependencies, test runners, features, frameworks, languages, and file lists remain absent or empty.
The focused `sniff repo package-manager`, `dependencies`, and `test-runner` commands opt into their
corresponding `RepoDetailRequest` instead of relying on accidentally enriched structure results.

### Package Discovery vs. Enrichment

A directory is a package boundary when it holds one of the file names in
`sniff::filesystem::repo::PACKAGE_MANIFEST_FILE_NAMES` (`Cargo.toml`, `package.json`,
`pyproject.toml`, `go.mod`). Code that lists package manifests should read that constant instead
of copying the names. Code that needs to know when packages *change* wants the larger set under
[Knowing when to detect again](#knowing-when-to-detect-again).

Discovery finishes before enrichment begins. Detectors return cheap `PackageSeed` values (`repo/seed.rs`)
— a normalized key, the `owner_root` the boundary was resolved against, the owning standard,
provenance, and matched evidence kinds — and `merge_seeds` collapses duplicate boundaries **before**
`create_package` runs. Enrichment therefore happens exactly once per unique boundary. Two detectors
resolving the same directory is normal; what was a defect was paying full enrichment for each and
merging afterwards.

`PackageSeed::owner_root` is load-bearing: enrichment runs in the frame the *detector* resolved the
boundary in, because Cargo `version.workspace = true`, npm's root-version fallback, and `Cargo.lock`
resolution all resolve against the owning workspace's root — not the repo root. Only `relative` and
`package_area` are re-framed to the repo-root catalog view. A nested Cargo workspace enriched
against the outer root would report the wrong inherited versions.

### Knowing when to detect again

A long-running program, such as a language server, keeps a detected repository instead of
detecting it on every request. It must detect again when a file that decides package membership
changes. Those files are called **discovery inputs**:

| Kind | Examples |
| --- | --- |
| Package manifests | `Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod` |
| Workspace files | `pnpm-workspace.yaml`, `go.work`, `nx.json`, `settings.gradle`, `pom.xml`, `*.sln` |
| Build-system files | Bazel, Pants, and Buck2 markers such as `WORKSPACE`, `BUILD`, `BUCK` |
| Ignore files | `.gitignore`, `.ignore`, which decide which directories detection looks in |

Lockfiles are not among them: they say which package manager a project uses, and never which
packages it has.

`sniff::filesystem::repo` offers three ways to use the set:

```rust
use sniff::filesystem::repo::{discovery_input_globs, discovery_inputs, is_discovery_input};

// 1. Ask a file watcher to report changes to them.
let globs = discovery_input_globs(); // ["**/Cargo.toml", ..., "**/*.slnx"]

// 2. Test one reported path. Directories detection skips do not count.
assert!(is_discovery_input(root, &root.join("pkg/Cargo.toml")));
assert!(!is_discovery_input(root, &root.join("node_modules/a/package.json")));

// 3. Without a watcher, list them now, and compare with an earlier list.
let files = discovery_inputs(root);
```

`is_discovery_input` judges a path by its spelling, so it also answers for a file that has been
deleted. Give it both paths in one spelling: a root reached through a symbolic link does not
contain the same file named through the link's target.

### Declared names and repeated ownership lookups

A package's `name` is a display label. Check `name_source` when you need a
manifest-backed identity: `PackageNameSource::Manifest` means a nonblank name
was read from Cargo.toml, package.json, pyproject.toml, go.mod, or a standalone
composer.json.
`PathFallback` means the label came from the relative directory path. Other
recognized manifests, such as requirements.txt, can establish a boundary
without declaring a name that this reader supports. Blank names use fallback;
nonblank names retain their written whitespace. Invalid TOML/JSON documents or
wrong value types cannot declare a name. JSON duplicate names retain the
existing last-wins behavior; TOML rejects duplicate keys. Go module directives
accept quoted or bare path tokens, require a unique name, and reject unknown
trailing directives, directives without their arguments, unclosed blocks, a
repeated `go` or `toolchain`, and version tokens outside Go's grammar; this
is bounded identity discovery: versions are checked for their form, never
resolved or selected.

A caller that needs to know *why* a `go.mod` names no module uses
`sniff::filesystem::repo::go::parse_go_mod(bytes)`: it returns the module
path (and the paths `replace` directives cover, each with its line and
column) or a `GoModError` with the 1-based line and column of the first
defect and the directive it belongs to: a missing, empty or repeated
`module` directive, anything but a comment after it, or any directive,
inline or in a block, without its arguments (`require` needs a path and a
version, `replace` needs `old [version] => new [version]`, and so on;
`GoModErrorReason::MalformedEntry`). It also rejects a second `go` or
`toolchain` directive (`DuplicateDirective`, located at the repeat) and a
version token without its directive's form (`InvalidVersion`, located at
the token), following `golang.org/x/mod/modfile`'s main-module rules:

| Token | Accepted form | Rejected example |
|---|---|---|
| `go` | `1.23`, `1.21.0`, `1.21rc1` (`GoVersionRE`) | `go sometime` |
| `toolchain` | `default`, `go1`, `go1.` + anything (`ToolchainRE`) | `toolchain stable` |
| `require`, `exclude`, `retract`, `replace` versions | canonical semver `vX.Y.Z`, optional prerelease (pseudo-versions), no build suffix but `+incompatible` | `require example.com/dep banana`, `v1`, `v1.2.3+meta` |

A `replace` to a directory (`./`, `../`, `/`, `.\`, `C:` and the like, in
any OS's spelling) takes no version (`InvalidVersion`), and one to a module
path needs one (`MissingReplacementVersion`). `parse_go_work(bytes)` reads a
`go.work` by the same rules over the directives a workspace allows and
returns its `use` paths and `replace` coverage; `GoModError::document`
says which file failed. The catalog's name reader is built on
`parse_go_mod` and keeps returning no name for an invalid file. Tree
Hugger's Go package resolver reads captured `go.mod` and `go.work` bytes
through them. The workspace detector's `use` listing does not; it stays a
lenient reader of member directories.

Serialized packages include `name_source: "manifest"` for declared names;
the fallback value is omitted. An older serialized catalog without this field
reads as `PathFallback`, because its name provenance cannot be proved.

For many file lookups, borrow one catalog with `PackageOwnershipLookup`:

```rust
use sniff::filesystem::repo::{PackageNameSource, PackageOwnershipLookup};

let owners = PackageOwnershipLookup::new(&repo);
if let Some(package) = owners.package_for_path(&absolute_source_path) {
    if package.name_source == PackageNameSource::Manifest {
        println!("{}", package.name);
    }
}
```

The lookup normalizes boundaries once and returns the deepest package for an
absolute native path. Root packages own their remaining descendants; `pkg-a`
never claims `pkg-a2`. Relative paths and paths outside the catalog root have
no owner. Resolve ownership before checking name usability: an unnamed nested
package still owns its files. Directory aliases follow canonical identity,
and duplicate aliases keep the first catalog entry. Missing files can still
be assigned through an existing ancestor. `RepoInfo::package_for_dir` retains
its existing single-lookup behavior.

### Lockfile Corroboration

After layers are built, each one gets a `LockfileObservation` (`repo/lockfile/`) that compares the
authority's lockfile with the manifest-derived member set. The manifest stays the membership
authority: the observation never adds or removes packages. The only side effect is provenance, and
only an exact `match` upgrades a layer and the seeds it owns to `PackageProvenance::Lockfile`.
Cargo reports `members_present` / `members_missing` instead, because `Cargo.lock` cannot
distinguish workspace members from other local crates, and never upgrades provenance. The library
README documents the wire vocabulary; this section covers how the work is shaped.

- **One source table.** `lockfile::sources::source` maps every `MonorepoStandard` to either
  candidate files in precedence order, a metadata-only fallback (Go, Gradle, Bazel), Rush's
  configuration-selected lockfile, or `not_applicable`. Only the first present candidate is
  selected, and a lower-priority file is never tried after the selected one fails.
- **Precedence of outcomes.** No source, then metadata failure, then absence, then a request that
  declines corroboration (`not_requested`), then metadata-only fallback (`unverifiable`), then a
  parse. The first four never open the file.
- **Request-scoped cache.** `ManifestStore::lockfile_presence` probes each path once per request,
  and `ManifestStore::lockfile` reads and parses a selected file at most once, caching typed
  failures (absent, metadata, read, parse) as well as successes. `Cargo.lock` has one shared parse
  that serves both dependency-version enrichment and corroboration. Nothing is cached across
  requests, so an edited lockfile is always seen.
- **Standalone lockfiles.** Poetry, PDM, and Composer have no workspace authority, so their
  lockfiles are reported beside the layers in `RepoInfo.standalone_lockfiles` from one metadata
  probe per tool at the repository root and each discovered package root. They are never read.
- **JSON with comments.** `bun.lock`, `rush.json`, and Rush's other configuration files go through
  `repo::jsonc::from_str` only, which allows comments and trailing commas and nothing else looser
  than JSON. `serde_json` rejects them; `jsonc-parser`'s defaults accept too much.

- **Strict dependency projection.** `repo::parse_cargo_lock_dependencies(path, bytes)` reads the
  same typed document for a caller that compares two versions of a `Cargo.lock` (Tree Hugger's
  repository report does). It returns every package record, identified by name, version and source,
  with the dependency references Cargo wrote (`"itoa"`, `"itoa 1.0.18"`, or
  `"itoa 1.0.18 (registry+…)"`); `CargoLockDependencies::resolve` finds the one record a reference
  names. An omitted `source` is a local package record, and an omitted `dependencies` list is
  empty. Unlike version enrichment, which skips a malformed entry, it rejects one: invalid UTF-8,
  TOML errors (duplicate keys and trailing text included), a wrong-typed `package`, `name`,
  `version`, `source` or `dependencies` (whole or per element), a malformed dependency spelling,
  and a record written twice are each a `CargoLockError` variant that names the key path
  (`package[2].dependencies[0]`) and, where known, the line.

Presence probes run even when corroboration is declined, a deliberate bounded cost that adds no
walk. `filesystem.repo.lockfile_probes` counts them; `filesystem.repo.lockfile_reads` and
`filesystem.repo.lockfile_parses` stay at zero for a structure request.

### File Inventory Projection

The file-tree walk runs once inside the shared filesystem view and is reused by every stage that needs it. When the caller's base directory falls within a specific package, the inventory stage produces a package-scoped view by filtering the shared inventory with path-prefix exclusions for sibling packages (`filter_inventory`). A single walk serves both the overall language breakdown and any package-scoped view.

When no narrowing is required, `filter_inventory` shares the source's classifications through the
`Arc` rather than copying them; any narrowing filter necessarily copies the retained classifications.

### Inventory Saturation

Classification stops at `MAX_FILES` (10,000 accepted). An inventory-**only** walk quits globally at
the cap. A combined walk keeps going for its still-active manifest, marker, or docs observers —
quitting would silently truncate the manifest index — but stops classification and its counters.

`FileInventory`, `FileAssociationBreakdown`, and `LanguageSummary` each carry `truncated: bool` and
`limit: Option<usize>`, Serde-defaulted and omitted when complete, so existing JSON consumers are
unaffected. When truncated, `limit` is the accepted-classification cap. Every public projection
reports the same completeness state.

`total_files_scanned`/`total_files` count the classifications represented in the result, not the
tree's actual file count. When truncated, callers use the new fields to tell the represented count
from a complete one.

**A truncated subset is unspecified across runs.** Parallel workers race for the bounded slots, so
which paths win is not a contract; making it one would require enumerating and ordering the whole
tree, defeating the early termination the cap exists for. Ordering is always sorted, and a complete
result (`truncated == false`) is fully deterministic for an unchanged tree. Tests for truncated runs
assert the cap, the flags, ordering, and path validity — never exact selected-path equality.

The focused `sniff files` command requests structure-only membership and Git identity,
with docs and formatting disabled. Its inventory walk starts at the owning package or
base directory, so unrelated repository files cannot consume its classification budget.
The association filter retains percentages of all files scanned in that scope; verbosity
does not change acquisition — a filtered verbose report only renders the matching paths
the captured observation already holds. A capped text report discloses the partial
sample, even if the selected association has no matches. See
[file association reports](cli/files.md).

### Git Status Layers

Git status collection has four code paths selected by the request (`GitRepo::detect_with_request`):

- **Identity only** (`is_identity_only()`): returns repo root, current branch, HEAD id, worktree flag, base repo root, and org/repo. This path performs **no working-tree status walk** and is the cheapest way to obtain repository identity through the plan API.
- **Dirty flag only** (`is_minimal()` — no commits, no file changes, no worktrees, no remote refresh; this is what `summary()` and `minimal()` request): one gix status walk that resolves only whether the tree is dirty. The per-category `staged_count` / `unstaged_count` / `untracked_count` fields are left at `0`.
- **Counts** (`include_file_changes: false` but not minimal — e.g. a request that also asks for commits or worktrees): one status walk that populates the staged/unstaged/untracked counts, without per-file detail (`get_repo_status_counts_detailed`).
- **Full status** (`include_file_changes: true`): per-file change details including delta kind and line-level diff stats. An additional `include_file_diffs` flag further opts into full unified diff payloads (used by `deep()`).

All status-bearing paths share the same `gix` repository handle opened once by `GitRepo::discover`. The identity-only path is the exception: it returns repository identity without scanning the working tree, and is the only request level below `summary()`/`minimal()`. For bare repo-root access without even branch/HEAD resolution, use the Tier-3 `GitRepo::discover().repo_root()` handle directly.

One `StatusContext` per status call holds the index, HEAD tree, worktree, object cache, and reusable
diff resources — previously these were resolved once per file *per side*. Each staged or unstaged
side loads its blob or worktree file **once** and runs **one** diff; both the line statistics and the
optional unified hunks are derived from that single diff result. Whole-file adds and deletes are
line-counted rather than diffed, so a stats-only request runs zero diffs, and counts-only,
dirty-flag, and identity requests load no blobs at all.

### Changed Paths

Two methods answer "which repository-relative paths are changed, and against which commit?" Neither
computes line statistics, patch text, rename similarity, history or inventory, and neither touches
the network. A third, for repository reports, adds Git's rename detection to the same observation
(see [Renames and moves](#renames-and-moves)).

- `GitRepo::observe_changed_paths(base)` returns a `ChangedPaths`: the `ResolvedChangedBase` it
  compared against and the changed paths as byte-native `GitPath`s. Use it when you will read the
  base commit's files afterwards (for example to compare symbols).
- `GitRepo::changed_paths(base)` returns the same path set as native `PathBuf`s. Use it when you
  only need to select files.

```rust
use sniff::filesystem::git::{ChangedBase, GitRepo};

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let paths = repo.changed_paths(ChangedBase::Omitted)?; // uncommitted changes only
let paths = repo.changed_paths(ChangedBase::from_token("main"))?; // plus committed differences from local main

let observed = repo.observe_changed_paths(ChangedBase::Upstream)?; // this branch's work since it forked
println!("{} at {:?}", observed.base.requested.label(), observed.base.commit_id);
if let Some(commit) = &observed.base.commit_id {
    let base_tree = repo.committed_tree_at(commit)?;
    for path in &observed.paths {
        let _then = base_tree.read_git_path(path)?; // the base side of each changed path
    }
}
```

#### Choosing the base

`ChangedBase` says which commit the working tree is compared against. A caller's text token maps
onto it with `ChangedBase::from_token`: exactly `head`, `upstream` and `default` are keywords, and
every other token, uppercase `HEAD` included, is an explicit Git reference. A branch literally named
`head` stays reachable as `refs/heads/head`.

| Base | Token | Base commit | `selected_ref` |
|---|---|---|---|
| `Omitted` | (none) | `HEAD`: uncommitted changes only | `HEAD` |
| `Head` | `head` | `HEAD`: uncommitted changes only | `HEAD` |
| `Upstream` | `upstream` | merge base of `HEAD` and the branch's configured upstream | the tracking ref, such as `refs/remotes/origin/main`, or a local branch |
| `DefaultBranch` | `default` | merge base of `HEAD` and the target of `refs/remotes/origin/HEAD` | that target, such as `refs/remotes/origin/main` |
| `Reference(token)` | anything else | the commit the token names, compared directly | the full ref the token resolved through (`refs/tags/v1`), or none for an object id or an expression such as `main~2` |

- **Merge base.** `upstream` and `default` use the merge base, so commits that landed on the other
  branch after this one forked are not reported as this branch's changes. An explicit reference is
  compared tip to tip.
- **Upstream** reads `branch.<name>.remote` and `branch.<name>.merge`. A remote of `.` names a local
  branch; any other remote is mapped to its tracking ref through that remote's fetch refspecs.
- **Default** reads the local symbolic ref `refs/remotes/origin/HEAD`, so it can lag behind the
  remote; nothing is fetched. The ref must be symbolic: one that points straight at a commit (as
  `git update-ref` writes it) names no default branch and fails with `BaseRefNotSymbolic`.
- **Unborn `HEAD`** (no first commit): `Omitted` and `Head` compare against the empty tree and report
  no commit id. Uppercase `HEAD` is an ordinary reference and fails. `upstream` and `default` need a
  `HEAD` commit, and `upstream` also needs a checked-out branch.

`ResolvedChangedBase` reports what was chosen: `requested` (whose `label()` is how reports name it,
`head` when omitted), `selected_ref`, `commit_id` (full hex, `None` only for the empty tree), and
`merge_base` (whether `commit_id` is a merge base rather than a tip).

When a merge-base form cannot select exactly one commit it fails with a typed error, and the caller
can supply an explicit base instead:

| Error | Cause |
|---|---|
| `NoUpstream` | the checked-out branch has no configured upstream |
| `BaseNeedsBranch` | `HEAD` is detached (for `upstream`) or unborn (for either form) |
| `MissingBaseRef` | the tracking ref, `refs/remotes/origin/HEAD`, or its target does not exist locally |
| `BaseRefNotSymbolic` | `refs/remotes/origin/HEAD` points directly at a commit instead of at a branch |
| `NoMergeBase` | `HEAD` and the selected ref share no history |
| `IncompleteHistory` | a shallow repository lacks the history to find one reliable merge base |
| `MultipleMergeBases` | a criss-cross merge left several best common ancestors (all are listed) |

#### What is reported

The path set is the **union** of four sources, deduplicated and sorted by path bytes:

1. paths differing between the base commit and `HEAD`, only when the two differ;
2. staged paths (tree-to-index);
3. unstaged paths (index-to-worktree);
4. nonignored untracked paths.

`HEAD` is resolved once and pins both the staged comparison and the committed one. One status walk
answers sources 2-4 **and** conflict detection; no blob is read. A path in several categories
appears once. Whether a path still exists on disk is the caller's concern: a staged deletion still
selects its path. File-type replacements (regular file to symlink or the reverse) count as
modifications in both changed paths and all dirty/status-count projections.

The two methods differ in one respect. `changed_paths` runs the repository's configured content
filters (`filter.<driver>.clean`) during the status walk, as `git status` does.
`observe_changed_paths` drops every `filter` section from an in-memory copy of the configuration
first, so no repository-defined command runs; end-of-line settings still apply, and the configuration
on disk is never changed.

#### Git paths

A `GitPath` holds a repository-relative path exactly as Git stores it: bytes with `/` separators,
which on Unix need not be UTF-8. `GitPath::new` rejects an empty, absolute or NUL-containing path and
empty, `.` or `..` components; `as_bytes()` returns the bytes and `escaped()` renders them with
invalid bytes as `\xNN`. `to_native_path()` gives the native relative path to join onto the checkout
root, keeping Git's `/` separators on every OS. On Unix it keeps the bytes. On Windows it fails with `SniffError::InvalidRepositoryPath` for a
name Windows cannot hold or that could alias another file: non-UTF-8, `<>:"|?*\` or control
characters (`:` also names an NTFS stream), a trailing `.` or space, a device name such as `CON` or
`com1.txt`, or an 8.3 short-name form such as `GIT~1`. `changed_paths` applies the same projection, so
it reports such a path as that error rather than as a lossy spelling.

Errors are failures, never empty results: a bare repository
([`SniffError::BareRepository`](../lib/src/error.rs)), any unmerged index entry
([`SniffError::MergeConflicts`](../lib/src/error.rs), naming every conflicted path anywhere in the
repository), an unresolved or non-commit reference, and wrapped gix failures. Renames surface as
delete/add pairs (only `observe_changed_paths_with_renames` also reports the edges), and nothing inside a submodule or nested repository entry is descended into.

Malformed or truncated indexes return `SniffError::Git` from status-bearing APIs,
including changed paths, dirty checks, category counts, rich status, and detailed
worktrees. An absent index and a valid empty index remain valid states. The shared
index boundary contains upstream decoder panics; optional object-cache sizing skips
unreadable indexes so identity, branches, tracking, and other metadata-only queries
remain available. Committed-file and path-history APIs also need a readable index
for gix attribute mappings and report typed failures; their compatibility wrappers
retain empty-on-error behavior. The committed-only merge predictor builds its own
attribute stack from captured trees and remains independent of the live index.
For example, `changed_paths(ChangedBase::Omitted)` fails on a
truncated index while `detect_with_request(&GitRequest::identity())` still reports
the repository's branch. Existing compatibility wrappers retain their documented
error-suppression behavior.

#### Renames and moves

`GitRepo::observe_changed_paths_with_renames(base)` is for a report that must show a moved file as
one change rather than a deletion and an addition. It makes the same observation as
`observe_changed_paths` (same base, same pinned `HEAD`, one status walk, filters disabled) and
returns a `ChangedPathsWithRenames`:

- `changed`: exactly the `ChangedPaths` `observe_changed_paths` reports for the same checkout;
- `renames`: every rename edge Git's similarity detection reported, each a `RenameEdge` with its
  `stage`, `source`, `destination` and whether both sides are the same object (`exact`);
- `moves`: the edges joined into `ChangedPathMove { base, current }` pairs.

Each of the three comparisons tracks renames with Git's defaults: a pair must be at least 50%
similar, at most 1,000 candidates are scored, copies are not tracked, and empty files are never
paired. Scoring similarity reads blobs, which is the only extra work.

| `RenameStage` | Compares | A destination is |
|---|---|---|
| `Committed` | the base commit with `HEAD` (only when they differ) | a file in `HEAD` |
| `Staged` | the `HEAD` tree with the index | a staged file |
| `Unstaged` | the index with the working tree | a nonignored untracked file |

Edges that share a path across stages join into one move. A file committed as `a.rs` → `b.rs`,
then moved in the index to `c.rs`, then renamed on disk to `d.rs` is one move from `a.rs` to `d.rs`:

```mermaid
flowchart LR
    a["a.rs (base)"] -- Committed --> b["b.rs (HEAD)"]
    b -- Staged --> c["c.rs (index)"]
    c -- Unstaged --> d["d.rs (working tree)"]
```

A chain joins only when it is unique, its first source exists in the base tree and not on the
current side, and its last destination exists on the current side and not in the base tree. Any
other edge stays in `renames` without a move: for example a rename from a file added after the
base, or one whose source path holds a new file again.

```rust
use sniff::filesystem::git::{ChangedBase, GitRepo};

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let observed = repo.observe_changed_paths_with_renames(ChangedBase::from_token("main"))?;
for moved in &observed.moves {
    println!("{} -> {}", moved.base.escaped(), moved.current.escaped());
}
```

### Working-Tree State

`GitRepo::working_state()` gives the working tree a content identity: the `HEAD` commit plus a hash
of every path `changed_paths(ChangedBase::Omitted)` reports. Use it to know whether a result
computed from the tree still describes it; the slow-test tool keys every recorded test run on it.

```rust
use sniff::filesystem::git::GitRepo;

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let state = repo.working_state()?;
println!("{}", state.id); // 16 hex digits
```

- The same commit with the same bytes gives the same `id`; an edit, a new untracked file, or a
  deletion changes it, and undoing the change restores it. Timestamps and ignored files never count.
- Each changed path carries a `PathContent`: `File(hash)` (xxHash of the bytes, via `biscuit-hash`),
  `Symlink(hash)` of the target (never followed), `Directory` (presence only), or `Absent`.
- Paths enter the id in Git's `/`-separated spelling, so it is the same on every OS for the same
  bytes.
- It inherits every `changed_paths` error: bare repositories and merge conflicts fail.
- Cost: one status walk plus one read per changed path, counted as `git.working_state.paths_hashed`
  alongside the shared `filesystem.io.*` counters. The CLI is `sniff repo state`
  ([`repo_state.md`](cli/repo_state.md)).

### Per-Path Tracked State

`GitRepo::tracked_state(paths)` answers "is this file a clean, committed file of the repository?"
for a handful of paths, without the full working-tree status walk `changed_paths` performs. Use it
when you need a verdict about specific files — Darkmatter, for example, grants a schema expression a
read of a file automatically only when that file is `Clean`.

```rust
use sniff::filesystem::git::{GitRepo, TrackedState};

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let file = biscuit_file::canonicalize_simplified(std::path::Path::new("docs/intro.md"))?;
match repo.tracked_state(&[file.clone()])?.remove(0) {
    TrackedState::Clean { index_blob, .. } => println!("committed as blob {index_blob}"),
    other => println!("not clean: {other:?}"),
}
```

Pass absolute, canonical paths (canonicalize them with `biscuit_file::canonicalize_simplified`);
the result has one `TrackedState` per input, in the same order:

| State | Meaning |
|---|---|
| `Clean { index_blob, head_blob }` | A regular file whose index blob and mode equal `HEAD`'s, and whose worktree bytes hash to the index blob. Both ids are full hex and equal. |
| `Dirty` | In the index, but changed: staged edit, worktree edit, added but not committed, deleted from disk, mode or type change, or a symbolic link (never followed). |
| `Untracked` | Not in the index and not ignored. A path that does not exist, and a directory, also report `Untracked`. |
| `Ignored` | Not in the index and matched by an ignore rule, including a rule on a parent directory. |
| `Conflicted` | Has unmerged index entries (a merge or rebase stopped on it). |
| `Filtered` | In the index, but a `filter` attribute applies (for example `filter=lfs` in `.gitattributes`). The disk bytes are not what Git stores, so it is never `Clean`. |
| `Outside` | Not part of this working tree: outside the root, inside `.git`, or inside a nested repository or submodule. |

"Hashes to the index blob" means after Git's own worktree-to-index conversion. With
`core.autocrlf=true` (common on Windows) a checked-out file has CRLF line endings while the
committed blob has LF; the conversion turns CRLF back into LF before hashing, so the file is still
`Clean`. `GitRepo::worktree_blob_id(path, bytes)` exposes that hash directly: the blob id `bytes`
would have if written at `path`. External filter drivers (such as Git LFS) are never run, so
`worktree_blob_id` returns an error for a path with a `filter` attribute, and for a path outside
the working tree.

Cost: one index read and one `HEAD` tree read per call, then per path an index lookup, a tree
lookup, an attribute or ignore check, and a metadata probe per parent directory. A tracked file is
read only when its size matches the size the index recorded (a different size is `Dirty`
immediately, as in Git); reads count toward `filesystem.io.file_opens` and
`filesystem.io.bytes_read`, and `git.status_walks` stays at zero. A bare repository fails with
`SniffError::BareRepository`, like `changed_paths`. Unlike `changed_paths`, a conflict elsewhere
in the repository does not fail the call; only the conflicted path itself reports `Conflicted`.

### End-of-Line Conversion

`GitRepo::eol_reader()` tells you what Git would store for a working-tree file once its line
endings are converted, and nothing else. Use it when you compare bytes on disk with committed
bytes (from a `CommittedTreeSnapshot`, which never converts) and want a checkout whose only
difference is CRLF line endings to compare equal, as `git status` would.

```rust
use sniff::filesystem::git::{EolConversion, GitPath, GitRepo};

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let reader = repo.eol_reader()?;
let path = GitPath::new("src/lib.rs")?;
let on_disk = std::fs::read(repo.repo_root().join("src/lib.rs"))?;
let as_git_stores_it = match reader.to_git(&path, &on_disk)? {
    EolConversion::Converted(bytes) => bytes,
    EolConversion::Unchanged => on_disk,
    _ => unreachable!("EolConversion is non_exhaustive"),
};
```

- **What decides the conversion.** The same settings Git uses, with Git's precedence: the `text`
  attribute, then the older `crlf` attribute when `text` is not set, then the `eol` attribute
  (which implies `text` unless the file is binary), and finally `core.autocrlf` for a path with
  none of those attributes. Converting to Git's form always means CRLF becomes LF; a lone CR is
  kept. For example, with `core.autocrlf=true` and no attributes, `one\r\ntwo\r\n` becomes
  `one\ntwo\n`, while a path with `-text` is `Unchanged`.
- **Automatic text detection.** Under `text=auto` (which `core.autocrlf` means for a path with no
  attribute) binary-looking content is left alone, and so is a file whose index blob already
  contains CRLF: Git does not rewrite line endings that were committed on purpose. The index blob
  is read only when the bytes contain a CRLF.
- **Only line endings.** No `filter` driver (for example Git LFS) ever runs, and `ident`
  (`$Id$`) and `working-tree-encoding` are not applied. Git's `core.safecrlf` round-trip check is
  skipped too: the reader writes nothing into Git.
- **Untracked paths.** A path need not be in the index; attributes and configuration still
  apply.
- **Captured once.** The reader captures configuration, attribute sources, and the index when it
  is created. Working-tree `.gitattributes` files are read as their directories are first visited;
  a `.gitattributes` that exists only in the index is used too. A missing index or attributes
  file is Git's empty default.
- **Errors.** `core.autocrlf` must be `input` or a Git boolean (`[core] autocrlf` with no value
  is true), and `core.eol` must be `lf`, `crlf`, or `native` in any case; anything else fails
  `eol_reader()` with `SniffError::InvalidGitConfig`, which names the key, the value, and the
  repository. (Git ignores a bad `core.eol`; it never changes what Git stores, but the reader
  refuses it rather than guess.) A repeated key takes its last value, as in Git. A bare repository
  fails with `SniffError::BareRepository`.
- **Threads.** The reader is `Send + Sync`; calls from several threads take turns on one lock.

Cost: creation reads the configuration, global attribute files, and the index once. Each
`to_git` call is one attribute lookup, plus one index blob read (counted as `git.blob_loads`)
only under automatic text detection when the bytes contain a CRLF.

### Committed Tree Snapshot

`GitRepo::committed_tree()` captures the tree committed at `HEAD` and lets you read files from it
later, even after the repository moves on. Use it when a decision must rest on what is committed,
not on what is on disk or staged: an uncommitted edit, a staged edit, and a file deleted from the
working copy are all invisible to it.

```rust
use sniff::filesystem::git::{CommittedEntry, GitRepo};

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let snapshot = repo.committed_tree()?;
match snapshot.read_file("config/policy.yaml")? {
    CommittedEntry::Blob { bytes, .. } => println!("{} committed bytes", bytes.len()),
    CommittedEntry::Absent => println!("not committed"),
    other => println!("not a file: {other:?}"),
}
```

- **Pinned at capture.** The snapshot records the commit and tree ids when it is created. A new
  commit, a branch switch, or a ref update afterwards does not change what it reads. In a linked
  worktree it captures that worktree's own `HEAD`.
- **Another commit.** `GitRepo::committed_tree_at(commit_id)` gives the same view of a commit
  you name, whatever `HEAD` is: for example a pull request's base and head, to compare the two.
  It takes only a full 40-character hex id, never a branch name, an abbreviation, or an
  expression such as `HEAD~1`, so the view cannot move under you; anything else, or an id that
  is absent or is not a commit, fails with `SniffError::Git`.
- **No commits yet.** A repository whose `HEAD` is unborn (fresh `git init`) is a valid, empty
  view: `commit_id()` and `tree_id()` are `None`, `paths()` is empty, and every read is `Absent`.
- **Read results.** `read_file(path)` returns one `CommittedEntry`:

| Entry | Meaning |
|---|---|
| `Absent` | No entry at that path, including a path below a file, symbolic link, or submodule. |
| `Blob { bytes, executable }` | A regular file's stored bytes; `executable` is mode `100755`. |
| `Symlink { target }` | A symbolic link's stored text. It is never followed; read the target yourself if you need it. |
| `Directory` | A directory. It has no bytes. |
| `Submodule { commit_id }` | A submodule, with the commit it pins. Its content is in another repository. |

- **Listing.** `paths()` lists every file and symbolic link (not directories or submodules),
  `/`-separated, in the same order as `git ls-tree -r --name-only HEAD`.
- **Byte-exact reads and listings.** `read_git_path(&GitPath)` reads like `read_file` but takes Git's
  own path bytes, so names that are not UTF-8 or contain `\` are read exactly.
  `entries_under(Some(&prefix))` lists every regular file, symbolic link and submodule below a
  directory (`None` lists the whole tree) as `CommittedTreeEntry { path, kind, object_id }`, in byte
  order, without loading any file content. A prefix that is not a directory in the tree lists
  nothing. `entry_kind(&GitPath)` answers what one path is (`CommittedPathKind::{File, Symlink,
  Directory, Submodule}`, or `None` when the tree has no entry there) from the trees on the way
  alone: the entry's own object is never opened, so a file whose blob is missing still reports
  `File`, while a missing tree on the way is an error.
- **Paths.** Pass repository-relative paths with `/` separators on every OS, Windows included.
  An empty path, an absolute path (`/x`, `C:/x`), an empty, `.`, or `..` component, a `\`, or a
  NUL fails with `SniffError::InvalidRepositoryPath`.
- **Errors are never absence.** A missing or corrupt object, an unreadable `HEAD`, or a `HEAD` that
  does not name a commit fails with `SniffError::Git`, never `Absent`. `paths()` also fails on a
  committed path that is not valid UTF-8, rather than returning a spelling that could not be read
  back.
- **Nothing runs.** Bytes come straight from Git's object database: no line-ending conversion, no
  LFS or other filter, no hooks, no `git` process. A file stored through Git LFS reads as its
  pointer text.
- **Threads.** The snapshot is `Send + Sync`; share it behind an `Arc` and read from any thread.
  Each read opens a short-lived handle on the already-open repository, so nothing is rediscovered.

Cost: capture reads `HEAD`, the commit, and the root tree. Each `read_file` reads one tree per path
component plus one blob (counted as `git.blob_loads`); `paths()` reads every tree once.

### Byte-Native Comparison Inputs

These APIs give a caller that compares two sides of a repository (for example a change report)
everything Git records, without the projections of `paths()` and `read_file`: names that are not
UTF-8, gitlinks, modes, and the difference between a missing object and an absent entry. Nothing
here runs a filter, hook, or `git` process.

```rust
use sniff::filesystem::git::GitRepo;

let repo = GitRepo::discover(std::path::Path::new("."))?.unwrap();
let base = repo.resolve_commit("main")?;            // full hex id; tags are peeled
let tree = repo.pin_commit_tree(&base)?;            // typed ObjectError on failure
for (path, leaf) in tree.entries()? {               // BTreeMap<Vec<u8>, TreeLeaf>
    println!("{} {} {}", leaf.mode.as_octal(), leaf.object_id, String::from_utf8_lossy(&path));
}
let index = repo.pinned_index()?;                   // stage-zero leaves, copied out
let untracked = repo.untracked_leaves(&index)?;     // nonignored, directories expanded
```

- **Tree leaves.** `CommittedTreeSnapshot::entries()` lists every blob, symbolic link, and gitlink
  keyed by raw path bytes, with its `LeafMode` (`Regular`, `Executable`, `Symlink`, `Gitlink`)
  and object id (the pinned commit for a gitlink). Only trees are read. A missing tree is
  `ObjectError::Missing`; a corrupt one is `ObjectError::Unreadable`.
- **Byte reads.** `read_file_bytes(b"caf\x80.txt")` is `read_file` for a raw Git path. Only `/`
  separates components; `\` and `C:` are ordinary name bytes. An empty path, a leading `/`, an
  empty, `.`, or `..` component, or NUL is `SniffError::InvalidRepositoryPath`.
- **Revisions.** `resolve_commit(revision)` accepts ref names, abbreviations, and expressions
  such as `HEAD~2`, reads local refs only, and fails with `SniffError::UnresolvedReference` or
  `SniffError::NonCommitReference` (a tree or blob). `pin_commit_tree(id)` is
  `committed_tree_at` with a typed `ObjectError`.
- **Objects by id.** `pinned_objects()` (or `snapshot.objects()`) is a `Send + Sync` handle;
  `reader()` gives a per-thread `ObjectReader` with `blob_size` (from the object header),
  `read_blob` (exact stored bytes), and `blob_id(bytes)` (what `git hash-object` prints, so disk
  bytes can be compared with a blob without loading it).
- **The index.** `pinned_index()` copies every stage-zero entry with its mode, object id,
  `intent_to_add`, and `skip_worktree` flags, gitlinks included. Sparse-index directory entries
  are expanded from their trees. A missing index file is empty. It fails with
  `IndexError::WorktreeRequired` (bare), `Conflicted { path }` (any stage 1–3 entry),
  `Unreadable`, or `Object` (a sparse directory's tree).
- **Untracked files.** `untracked_leaves(&index)` walks the worktree with gix's index-aware
  directory walk using ignore rules only: untracked directories are expanded to their files and
  symbolic links, ignored entries are skipped, and an untracked directory holding its own
  repository is listed in `nested_repositories` instead of being entered. It never runs the
  status pipeline, whose index/worktree comparison can run clean filters.
- **Worktree settings and submodules.** `worktree_capabilities()` reports `core.fileMode`,
  `core.symlinks`, `core.ignoreCase`, and `core.precomposeUnicode`. `gitlink_checkout(path)`
  reads only the `HEAD` of the checkout at a gitlink path: `None` when it has no `.git` (not
  initialized), an error when its `HEAD` is unborn or unreadable.

### Focused Git Metadata

`GitRequest.metadata` is an `Option<GitMetadataRequest>` giving fine-grained control over commits,
ref decorations, branches, divergence, remotes, tracking, config, and worktrees.

**`None` means "derive legacy behavior from the coarse fields", never "collect nothing".** The
`wants_*` accessors are the single place that rule lives; do not re-derive it at a call site.

`#[serde(default, skip_serializing_if = "Option::is_none")]` is the whole compatibility story, and
both halves are load-bearing: every preset leaves the field `None`, so preset JSON stays
**byte-identical**, and plans serialized before the field existed still deserialize.

Controls **narrow, never widen**: `summary().metadata(GitMetadataRequest::all())` still collects no
commits, because `commit_count: 0` wins. `full()` keeps paying for branch divergence by design — the
preset's published `ahead`/`behind` values are contract — so only an explicit
`branch_divergence(false)` skips the two reachability walks per non-current branch.

`GitRequest::skip_worktree_conflicts(true)` keeps worktree detail but skips each worktree's
merge-conflict prediction, leaving `has_conflicts` `None`. The focused status report
(`detect_repo_git_status`) chooses more finely with `GitStatusOptions::worktree_prediction`:

| `WorktreePrediction` | Worktrees predicted | Used by `sniff repo git-status` for |
| --- | --- | --- |
| `Disabled` (default) | none | `--compact` text |
| `Current` | the one the report starts in, unless `worktree` selects another | text |
| `AllDetailed` | every worktree examined in detail: the current one, or all with `refresh_remotes` | `--json` |

`WorktreeInfo`'s `ahead`, `behind`, `merged`, `dirty`, `changed_files`, and `has_conflicts` are
`Option`s, serialized as `null` when they were not examined or could not be known. So
`Some(0)` and `Some(false)` are always real answers:

```rust
match worktree.has_conflicts {
    Some(true) => println!("merging {} would conflict", worktree.base_branch),
    Some(false) => println!("merges cleanly"),
    None => println!("not checked, or unknown"),
}
```

`PreparedGitStatus::current_prediction_requested` tells the two meanings of `None` apart for the
current worktree: when it is `true`, a missing answer means the prediction failed.

One request-scoped `RefSnapshot` performs a single ref-store iteration and peels only the local,
remote-tracking, and tag refs needed by that request. Recent-commit decorations, local branches,
remote details, tracking status, and containment reuse that observation; focused combinations never
re-glob remote tips. Linked-worktree paths, branches, detached state, and HEAD IDs come directly from
gix worktree proxies and their administrative `HEAD` files. Metadata-only requests therefore open no
linked checkout as a repository. Full worktree status/details retain a parallel repository-open
fallback only for checkouts whose index and working tree are not represented by the already-open
current handle.

### Bounded Path History

`commits_for_path_at`/`get_commits_for_path` take `PathHistoryOptions` and return a
`PathHistoryResult { commits, commits_scanned, history_exhausted, limit_reached }`. The bound is a
commit count, not wall time, so identical repositories have equivalent completeness on every machine.

**`history_exhausted` and `limit_reached` are not complements.** A walk that satisfied `count` before
either boundary reports both `false`. That third state is why the API is not a bare `Vec<CommitInfo>`:
a short vector cannot distinguish "history exhausted" from "gave up early", and would make an
incomplete answer look authoritative.

The default bound is `DEFAULT_PATH_HISTORY_SCAN_LIMIT` (10,000); a zero bound is rejected in favor of
it, since zero would return an empty history indistinguishable from "path never touched". The bound
caps the **tail** — stopping at `count` matches is what keeps the common case cheap — so sparse or
absent-match paths are what it actually protects.

Deep remote containment builds a target set from the requested commit IDs and stops each remote-tip
ancestry walk once every target reachable on that walk has been found. This is a reachability bound,
not a time bound: date-window history stays correct under skewed commit timestamps, and no age-based
early stop is used.

### Subprocess Deadlines

Every subprocess goes through `process::run_with_timeout` or its builder-capable
`process::run_command_with_timeout` form, which own the deadline, concurrent pipe draining, and
process-tree termination/reaping. A probe that must also choose its Windows creation flags (the
windowless [shell lookups](topics/windows-shells.md)) uses the same core with its own `TreeConfig`.
`process::run_command_observed` is that core with a callback that runs on the calling thread as soon
as the child exists, once per started child even when the command later fails or times out, so a
caller can count starts exactly as `process.spawns` does. If the callback panics, the child is killed
and reaped before the panic continues.
The builder form preserves caller-configured working directories
and environments. The process tree is owned by the public `sniff::process::ProcessTree` (a dedicated
process group on Unix, a kill-on-close Job Object attached before the child runs on Windows), so
descendant-held pipe handles cannot extend the helper's deadline. **Never poll `try_wait()` over a
piped stdout you are not draining** — the child blocks in `write()` past one pipe buffer (64 KiB
Linux, ~16 KiB macOS), never exits, and gets killed at its deadline with its output lost.

The one change the builder form makes to a child's environment is the Git installation hint. On
native Windows the first `gix` repository open in a process starts `git` (through Git for Windows'
launcher, with a hidden console) to ask where Git is installed, unless `EXEPATH` names the
installation. The `sniff` CLI's `main` calls `sniff::programs::git_program::name_installation_for_gix`
before it builds the Tokio runtime, which sets `EXEPATH` to the installation's top directory when
neither `EXEPATH` nor `GIT_EXEC_PATH` is set and the `git` on `PATH` belongs to a recognized
installation; off Windows it does nothing. `run_command_with_timeout` then removes that `EXEPATH`
from every child (`forget_installation_hint`), so a version probe or package-manager command sees
the environment it would have inherited. An `EXEPATH` the caller set is never removed. `wt` uses
the same two functions; the installation layouts they recognize are described in
`worktree/docs/git-for-windows.md`.

What the owner guarantees and where it stops, on each OS, is described in
[Process trees](./topics/process-trees.md). In short: on Windows nothing escapes once the owner is
attached; on Unix a descendant that forks *and* `setsid()`s entirely between two descendant samples
(`DESCENDANT_SAMPLE_INTERVAL`, 250 ms), whose parent then exits, can escape.

The public `sniff::process::ForegroundHandoff` (`process/foreground.rs`) serves other crates' owned
*interactive* children. On Unix an owned child leads a background process group, which the terminal
stops when it reads the keyboard; the handoff makes that group the terminal's foreground group from
the child's `pre_exec` hook and restores the caller's group and `termios` afterwards. It holds
terminal state only, never a process, and Sniff's own probes do not use it. Its rules (ordering,
inactive guards, one active handoff per process, restoration and error priority) are in
[Process trees](./topics/process-trees.md#handing-the-terminal-to-an-interactive-child).

Whether a caller reaches that residual depends on what it runs. Sniff's *detection* probes are a
fixed, in-tree set of well-known commands, none of which daemonize. The *installation* boundary is
different: it executes third-party package managers (Brew, npm, pip, Cargo, Go) and downloaded
remote shell installers, whose lifecycle and build hooks may fork and detach. On Unix, therefore, a
timed-out installation may leave a detached descendant running and still modifying the host after
sniff reports the timeout. Installation results carry `InstallCapturedResult::timed_out` so callers
can distinguish that best-effort outcome from a clean non-zero exit.

Sampling is deferred by a full interval, so a probe that completes within 250ms — nearly all of them
— performs **zero** process-table scans. This matters: one `sysinfo` all-process refresh measured
16–33ms on a 1,518-process macOS host, so scanning on the success path would have dwarfed the probes
themselves. Cleanup scans only when descendants were actually recorded, or on a failure path where
the deadline has already elapsed.

Deadlines are policy and live in `process::timeouts`: 3s for service, Windows locale, BurntToast,
program-schema, and NTP commands; 5s for `diskutil`; 2s for host-capability probes; and 30s for
explicit remote refresh. Installation commands use the caller's `InstallOptions::timeout_secs`
(30s by default). Changing one is a policy change, not an incidental refactor. Tests inject short
deadlines rather than sleeping for a production one.

Service enrichment is chunked, not per-service: systemd was `1 + N_running` spawns and runit was `N`;
both now batch at `ENRICHMENT_CHUNK` (128), which bounds command-line length only — not how many
services get reported. A failed or timed-out chunk degrades only its own services and never discards
a healthy chunk. Failure of a primary listing returns the backend's existing unavailable/empty
result; a timeout during enrichment returns the successfully parsed partial list. Diagnostics are
`tracing` events, never terminal noise.

### Remote Snapshot

`RemoteRepoSnapshot` (`remote/snapshot.rs`) is the remote analogue of the observation index:
metadata, default branch, and tree are resolved **once** per `fetch_report`. All four providers
(GitHub, GitLab, Gitea, Bitbucket) are now 1 metadata + 1 tree per report. The three hooks
(`snapshot`, `list_documents_with`, `detect_cicd_with`) are **defaulted**, so a downstream provider
adopting none still works; a provider adopting `list_documents_with` must override `list_documents`
too, or the default re-enters it and recurses.

`RemoteTree::available` is not the same as an empty `files`: `false` means the fetch failed and the
tree carries no evidence, so a projection degrades rather than concluding "absent". Metadata is
required; a tree failure never sinks a report.

A provider-reported truncated tree is not complete evidence. Continuations are counted under
`remote.api_requests.tree_continuation`, separate from `tree`, so a correctness-preserving
continuation stays distinguishable from a duplicate root request.

WAN IP detection reuses one blocking client across the ladder and queries **at least two** default
HTTPS endpoints **sequentially**, stopping at the first strictly parsed IP — so a successful first
attempt discloses the caller's address to exactly one endpoint. Response bodies never reach an error,
log, or counter.

A **bare repository** (no working directory) discovers successfully — its refs, HEAD, and objects are all readable, so `current_branch()`, `head_id()`, and commit queries stay valid. `GitRepo::is_bare()` reports the distinction, `repo_root()` falls back to the git directory, `try_current_worktree_name()` is `None`, and `merge_conflicts()` is empty (no index). Worktree-dependent APIs (`collect_changed_paths`, `detect_repo_identity_with_repo`) reject a bare repository with `NotARepository` rather than walking the git directory as if it were a source tree; `GitRepo::changed_paths` rejects one with `SniffError::BareRepository` for the same reason.

### Actual and Predicted Merge Conflicts

Sniff deliberately separates live index observation from branch-tip prediction:

- `merge_conflicts_at(path)` returns the sorted repository-relative paths in
  non-zero live-index stages. It observes an in-progress merge, rebase,
  cherry-pick, or revert and returns an empty list outside a repository.
- `merge_conflicts_with_branch_at(path, incoming_branch)` predicts the paths
  produced by merging the exact named local branch (`theirs`) into the attached
  current local branch (`ours`). Missing repository or branch prerequisites are
  errors rather than clean results.

Both prediction and `WorktreeInfo::has_conflicts` ask Git to do the merge, with
`git merge-tree` (Git 2.38 or newer). Git works in a temporary repository that
is deleted afterwards, so refs, the live index, the worktree and the stored
objects do not change. One trace can remain: Git may refresh the modification
time of a stored object that the merge would have written again.

Only Git itself runs. Merge drivers, filters and hooks that the repository
configures never do, and nothing is downloaded. The `git` that runs is the first
one on `PATH`, unless it lies inside the repository; that is an error.

If Git is missing or older than 2.38, Sniff merges in memory with the `gix`
library instead. Any other failure of Git is an error, never a reason to try
the second way. The two agree except where a directory was divided between two
others while the other branch added a file to it: Git reports a conflict there
that names no path, which is an error here, and the merge in memory keeps the
file where it was added.

Some repositories get an error instead of a prediction, because a guess could
be wrong:

| Situation | Example | Why |
| --- | --- | --- |
| A changed file uses a configured program | `*.lock merge=ours` with `merge.ours.driver` set | Only that program knows the result. This includes a driver configured under a built-in name, such as `merge.union.driver`: Git runs it instead of its own |
| A merge setting is invalid | `merge.renames = maybe` | Git refuses to merge with it |
| Both branches moved a submodule to different commits | `libs/parser` | The submodule's own history decides, and it is not read |
| A commit that both branches share is missing | a damaged repository | The branches would look unrelated |
| The branches have no common ancestor, or a shallow clone may hide it | `git clone --depth 1` | Git refuses the merge, or its result is unknown |

Rename detection is the expensive part of a merge in memory: it compares the content
of every deleted file with every added one, which took 12 seconds on a branch
where `main` had added 7,488 files and deleted 50. Git took 0.06 seconds for the
same merge. Without Git, detection therefore runs
only when a rename could change the answer. That is the case when a path one
side added or deleted was also changed by the other side, or lies above or below
such a path. For example, if `main` renames `old.rs` to `new.rs`:

- your branch edited `old.rs`: renames are detected, so the edit is merged into
  `new.rs`
- your branch never touched `old.rs` or `new.rs`: detection is skipped, because
  a rename and a separate delete and add merge to the same result

A prediction without Git that does need rename detection on long-diverged
branches still pays its full cost. Branches with more than one merge base always
detect renames.

### Comparing Two Commits

`ComparisonContext::compare` answers two questions about a branch and a target:
how far they have diverged, and, on request, whether one would merge into the
other.

```rust
use sniff::filesystem::git::{
    ComparisonContext, GitRepo, MergeDirection, MergePolicy, Prediction,
};

let repo = GitRepo::discover(path)?.expect("a repository");
let context = ComparisonContext::capture(&repo, MergePolicy::CommittedOnly)?;
let result = context.compare(
    branch_id,                  // full commit IDs
    target_id,
    MergeDirection::IntoTarget, // merge the branch into the target
    Prediction::Requested,
)?;
if result.is_clean == Some(false) {
    println!("{} ahead, {} behind, would conflict", result.ahead, result.behind);
}
```

`is_clean` has three values, so test for the one you mean:

| Value | Meaning |
| --- | --- |
| `Some(true)` | the merge would succeed, or one commit already contains the other |
| `Some(false)` | the merge would conflict, or the histories are unrelated |
| `None` | not requested, or not known; the counts are still valid |

This is how a requested prediction is decided:

```mermaid
flowchart TD
    A["Count the commits on each side"] --> B{"Is either count zero?"}
    B -->|yes| Clean["Some(true)"]
    B -->|no| C{"Is there a common ancestor?"}
    C -->|"no, in complete history"| Conflict["Some(false)"]
    C -->|"hidden by a shallow clone"| Unknown["None"]
    C -->|yes| D{"May the merge be predicted?<br/>(settings, drivers, filters, submodules)"}
    D -->|no| Unknown
    D -->|yes| E["git merge-tree, once"]
    E -->|exit 0| Clean
    E -->|exit 1| Conflict
    E -->|"Git missing or too old"| F{"Is a rename search needed?"}
    F -->|yes| Unknown
    F -->|no| G["Merge in memory"]
    G --> Clean
    G --> Conflict
    E -->|"any other failure, or 30 seconds passed"| Unknown
```

`None` covers every failed prediction. It also covers a merge without Git that
would need the slow rename detection described above, because `compare` is made
for lists of many branches. `merge_conflicts_with_branch_at` runs that detection
instead, because its caller asked about one branch.

The direction changes the merge, for example whose `.gitattributes` apply, but
never the counts. No merge runs when one commit contains the other.

### Capturing What a Branch Comparison Reads

Two commits alone do not decide how two branches compare. Git also reads the
configuration and up to three kinds of record that change what the history
looks like:

- **replacements** (`git replace`): one object stands in for another
- **grafts** (`info/grafts`): a commit gets other parents
- a **shallow boundary** (`git clone --depth`): history ends early

`ComparisonContext::capture(&repo, policy)` reads all of that once. Every
answer from one context then uses the same inputs, even if the repository
changes in between:

```rust
use sniff::filesystem::git::{ComparisonContext, GitRepo, MergePolicy};

let repo = GitRepo::discover(path)?.expect("a repository");
let context = ComparisonContext::capture(&repo, MergePolicy::CommittedOnly)?;

// For each commit on the first-parent line of `to` that `from` lacks,
// newest first: how many parents it has.
let rows = context.first_parent_rows(from_id, to_id)?;

// Later: may results from `context` be reused?
let unchanged = context.same_inputs(&ComparisonContext::capture(&repo, MergePolicy::CommittedOnly)?);
```

Commits are full hexadecimal IDs, never branch names, so a branch that moves
meanwhile cannot change the question.

`MergePolicy` says which programs may run besides Git. With `CommittedOnly`,
none: Git works in a temporary repository that contains only validated
settings. With `LiveDrivers`, Git works in the real checkout and may run the
merge drivers configured there. If Git is missing under `LiveDrivers`, Sniff
merges in memory only when nothing in the checkout could change the result: no
driver or filter applies, and the attribute files on disk and in the index are
those of the commit that is merged into.

In a repository with ordinary history, Sniff counts commits itself. When a
replacement, graft or shallow boundary is present, only Git's own answers are
used, because the library Sniff reads repositories with does not follow all of
these records the way Git does.

A capture fails, with the file and line where there is one, rather than
continue with incomplete inputs. The cases are:

- a repository that uses SHA-256 or the `reftable` ref format
- a malformed replacement, graft or shallow record
- an environment variable that gives Git other history or objects, such as
  `GIT_REPLACE_REF_BASE` or `GIT_OBJECT_DIRECTORY`
- borrowed object stores (`objects/info/alternates`) that are missing, or that
  are reached through a relative path written in *another* store's file; list
  such a store by its absolute path

An invalid merge setting does not fail the capture. It only prevents
predictions, so commit counts stay available. A configuration file that cannot
be parsed at all fails earlier: `GitRepo::discover` returns an error that names
the file and line.

A **partial clone** (`git clone --filter`) lacks some objects and normally
downloads them when a command needs one. A comparison never does. With
`CommittedOnly` the temporary repository does not know where to download from.
With `LiveDrivers`, Sniff tells Git not to, and first checks that the installed
version obeys: 2.46 or newer, or one of the patch releases 2.39.4, 2.40.2,
2.41.1, 2.42.2, 2.43.4, 2.44.1, and 2.45.1 or a later one of the same series.
With another version, or when a needed object is missing, there is no answer.

### Parallel Program Detection with Shared Executable Index

`ProgramsInfo::detect()` first builds a single `ExecutableIndex` by scanning every `PATH` directory and macOS app bundle location once. All 8 program categories then share this index via `Arc` and perform O(1) HashMap lookups instead of redundant filesystem traversals. The categories themselves run in parallel using `rayon::join` pairs (editors+utilities, language+OS package managers, TTS+terminals, headless audio+AI clients). Rayon handles the nested parallelism correctly, distributing work across its thread pool without spawning excess threads.

The net effect: the PATH scan runs once instead of eight times, macOS bundle detection runs once instead of eight times, and per-program lookups are HashMap hits rather than `which` invocations.

On Windows, `ExecutableIndex::build()` also populates a `WindowsIndex` holding two HashMaps: `app_paths` (from a HKLM+HKCU registry walk) and `install_roots` (from a one-level directory walk of `Program Files`, `Program Files (x86)`, and `LocalAppData\Programs`). Warm-cache cost: 40–80 ms serial, inside the existing build-once budget. Non-Windows builds do not compile this code.

### Editor Launch Facts and the Display Session

A program that opens "the user's editor" needs three answers before it
launches anything: does the editor run in the terminal or open a window, how is
it told to wait until the file is closed, and is there a display for a window
to appear on. Sniff answers all three, so a caller never keeps its own table
of editor flags.

**Surface and wait flags.** Every `Editor` variant has an `EditorSurface`
(`Terminal`, `Gui`, or `Both`) and the arguments that make it block:

```rust
use sniff::programs::{Editor, EditorSurface};

assert_eq!(Editor::Vim.surface(), EditorSurface::Terminal);
assert_eq!(Editor::VSCode.wait_args(), &["--wait"]);
assert_eq!(Editor::Kate.wait_args(), &["--block"]);
assert!(Editor::Emacs.can_block());   // `Both`: blocks when run in a terminal
assert!(!Editor::Lapce.can_block());  // GUI editor with no verified wait flag
```

| Editors | Surface | Wait arguments |
|---|---|---|
| Vi, Vim, Neovim, Nano, Helix, Micro, Kakoune, Amp | `Terminal` | none (they block by nature) |
| Emacs, XEmacs | `Both` | none |
| VS Code, VSCodium, Sublime Text, Zed, TextMate, BBEdit, and the JetBrains IDEs | `Gui` | `--wait` |
| Kate | `Gui` | `--block` |
| Lapce, Geany | `Gui` | none: they return at once, so `can_block()` is `false` |

`can_block()` is `false` only for a GUI editor with no wait arguments. A caller
that must wait for the user to finish should never launch such an editor.

**Recognizing a configured command.** `Editor::identify(program)` maps one
program path or name, such as the first word of `$EDITOR`, to an editor:

```rust
use sniff::programs::Editor;

assert_eq!(Editor::identify("/usr/local/bin/code"), Some(Editor::VSCode));
assert_eq!(Editor::identify("code.cmd"), Some(Editor::VSCode));     // Windows shim
assert_eq!(Editor::identify("code-insiders"), Some(Editor::VSCode));
assert_eq!(Editor::identify("nvim.appimage"), None);               // only .exe/.cmd/.bat/.com are stripped
assert_eq!(Editor::identify("my-wrapper.sh"), None);               // unknown command
```

Only the final path component is compared, so a directory with spaces in its
name is fine; split the command line yourself and pass the program alone. The
comparison is case-insensitive on Windows and exact elsewhere, and covers each
editor's binary name, its alternate binary names, and a few extra names that
discovery does not probe for (`code-insiders`, `helix`). `None` means "unknown
command", which a caller usually trusts to block.

**Display session.** `sniff::os::detect_display_session()` reports whether a
GUI program can open a window from this process:

| Host | `DisplaySession` |
|---|---|
| macOS, Windows | always `Available` |
| Linux, WSL1, WSL2 | `Available` when `DISPLAY` or `WAYLAND_DISPLAY` is non-empty, else `Unavailable` |
| any other OS | `Unavailable` |

```rust
use sniff::os::{detect_display_session, display_session_from, DisplaySession, OsType, RuntimeEnvironment};

if detect_display_session().is_available() {
    // a GUI editor can open a window
}

// The same rule over an explicit environment, for tests:
let headless = display_session_from(OsType::Linux, RuntimeEnvironment::Wsl2, |_| None);
assert_eq!(headless, DisplaySession::Unavailable);
```

Like `current_user_id()`, the display session is produced only on demand. It
is not part of `OsInfo`, host inventory, `sniff --json`, or any cache, because
it describes one process's environment rather than the host.

## Performance Evidence

Performance claims in sniff are judged by **work removed**, not wall time. `sniff::performance`
provides the evidence: stable counter names live in `sniff/lib/src/performance/counters.rs` and are a
contract — renaming one invalidates every archived baseline. An absent counter means zero.
`cargo run -p sniff --release --example work_counts` prints the baseline table for the standard cases.

Read this before quoting any timing:

- **Counters, not wall time.** Hosted runners and a loaded dev box swing timings by 2x+ on identical
  code. A Criterion run at load 57–87 on 16 cores reported **+330%** for a case whose counters were
  byte-identical. Always keep an unchanged case in the run as a drift bracket.
- **Compare only within the same OS and runner class.** There is no universal cross-OS wall-clock
  threshold, and none should be added.
- **A high counter is not by itself duplicate work — attribute before optimizing.**
  `filesystem.io.metadata_probes` sits at 13,275 against 4,685 walked entries on the 375-package
  fixture, which reads like the dominant reuse defect. It is not: per-path attribution found 12,675
  distinct and 600 redundant, only 4.5%. Those probes *are* the detection contract ("does
  `<pkg>/vitest.config.ts` exist?"), asked once each, about paths the walk legitimately does not
  answer.
- **Sampling on macOS costs ~7x.** Read a sampled profile for composition (does this symbol appear at
  all?), never for absolute attribution.
- **Parallel workers need explicit collector propagation or their counts vanish.** This has bitten
  four times. Any new `build_parallel`/`spawn` site must carry a collector, or it silently reports
  zero — a counter that *drops* when you add work is this bug, not the code under test.

Archived-baseline caveats, which are why phase tables are not interchangeable:

- Phase 1's `filesystem.io.file_opens`/`bytes_read` **under-report** every case that built a manifest
  index, because `ManifestIndex::build`'s workers carried no collector.
- `git.file_diffs` **under-reports before Phase 5**: `text_hunks` ran a full diff per patch side
  without incrementing it. Phase 5 collapsed stats+patch onto one diff per side, so the counter does
  not move while the real work halves — `git.blob_loads` is the counter that shows it.

## Common Caller Profiles

### CI Tool (Fast Context)

Needs OS and hardware identity for build metadata, basic git status, and the package list. No audio devices, no WAN IP, no per-file diffs.

```rust
let plan = DetectionPlan::new()
    .os(OsRequest::summary())
    .hardware(HardwareRequest::summary())
    .without_network()
    .filesystem(FilesystemRequest::new()
        .git(GitRequest::summary())
        .repo(RepoRequest::structure())
        .without_file_inventory()
        .without_docs());
```

Estimated cost: **<200ms**

### IDE Plugin (Session Startup)

Needs git context with recent commits and file changes, plus repo structure. Hardware and network are irrelevant.

```rust
let plan = DetectionPlan::new()
    .without_hardware()
    .without_network()
    .filesystem(FilesystemRequest::new()
        .git(GitRequest::full().commit_count(5))
        .repo(RepoRequest::structure())
        .without_file_inventory());
```

Estimated cost: **200-500ms**

### Full Audit (CLI Default)

The `sniff` CLI's default invocation. Returns everything at full detail.

```rust
let result = detect()?;  // equivalent to DetectionPlan::default()
```

Estimated cost: **2-5s** (dominated by audio detection and WAN IP lookup)

### Library Composition (darkmatter-style)

Downstream libraries that need only a few specific pieces. Uses module-level functions directly, bypassing `SniffResult` entirely.

```rust
use sniff::filesystem::git::GitRepo;
use sniff::filesystem::repo::detect_repo_structure;
use sniff::hardware::detect_hardware_summary;

let git = GitRepo::discover(path)?;
let repo = detect_repo_structure(path)?;
let hw = detect_hardware_summary()?;
```

Estimated cost: **varies by what's called**

## Reading `blast_radius` Metadata in Detail

`sniff blast-radius` and the documentation loaders read a document's
`blast_radius` list leniently: a missing key is "no declaration", a value
that is not a list declares nothing, and non-string elements are dropped.
A caller that must report malformed metadata instead calls
`sniff::filesystem::docs::parse_blast_radius_detailed(value, repo_root)`
with the raw YAML value of the key (`None` when the key is absent). The
returned `BlastRadiusParse` says whether the key was present, lists each
valid entry with its index and normalized path (the same `.`-segment and
absolute-under-root normalization the command uses), and lists every problem
as a `BlastRadiusIssue`. Normalization is lexical only: an entry can still be
absolute (outside the root), contain `..`, or be empty (it was only `.`
segments), so the caller decides which entries name a repository file.

| Issue | Example |
|---|---|
| `ExplicitNull` | `blast_radius:` or `blast_radius: null` |
| `WrongFieldType` | `blast_radius: src/lib.rs` (a string, not a list) |
| `NonStringElement { index }` | `- 42` |
| `EmptyString { index }` | `- ""` |

Valid entries are kept beside the issues, so `["a.rs", 42]` yields entry 0
and an issue at index 1. The lenient reading used by the command is a
projection of this result and is unchanged.

## Legacy API

`SniffConfig` predates the plan-based API and uses boolean skip flags and a flat `deep` flag. It remains supported through a `From<SniffConfig> for DetectionPlan` conversion. New code should prefer `DetectionPlan` directly.

```rust
// Legacy style (still works)
let config = SniffConfig::new()
    .skip_network()
    .deep(true)
    .commit_count(5);
let result = detect_with_config(config)?;

// Equivalent plan-based style (preferred)
let plan = DetectionPlan::new()
    .without_network()
    .filesystem(FilesystemRequest::new()
        .git(GitRequest::deep().commit_count(5)));
let result = detect_with_plan(plan)?;
```

## Design Rationale

**Why request types instead of feature flags?** A flat set of booleans doesn't compose. `FilesystemRequest` nests `GitRequest` and `RepoRequest` because filesystem detection genuinely depends on git and repo results (e.g., repo root comes from git discovery, doc detection uses package boundaries). The nesting reflects real data flow.

**Why named constructors?** `summary()`, `full()`, and `deep()` encode the most common usage patterns as discoverable entry points. Callers start from a preset and tune with builder methods rather than constructing from scratch, which prevents "forgot to set a flag" mistakes.

**Why are Programs and Services separate?** They detect globally-installed software, not project-scoped data. Including them in `DetectionPlan` would be misleading since `base_dir` has no effect on their results. They also have no dependency on any other domain's output, so there is no shared-work benefit from co-scheduling them.

**Why `Option<T>` for domain results?** A `None` in `SniffResult.hardware` means "not requested," not "detection failed." This lets callers distinguish between skipped domains and domains that returned empty data, which matters for serialization and downstream display logic.
