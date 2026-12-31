# Sniff Repository and Remote Semantics

Use this reference for monorepo topology, aggregate output, worktrees, Git
conflicts, and provider queries.

## Contents

- [Topology model](#topology-model)
- [Aggregate projection](#aggregate-projection)
- [Worktrees](#worktrees)
- [Recent commits](#recent-commits)
- [Conflicts and branches](#conflicts-and-branches)
- [Per-path tracked state](#per-path-tracked-state)
- [Committed tree snapshot](#committed-tree-snapshot)
- [Remote snapshots](#remote-snapshots)
- [Focused providers](#focused-providers)

## Topology model

`filesystem::repo::PACKAGE_MANIFEST_FILE_NAMES` is the one public list of
package manifest file names; use it instead of copying the names.

`filesystem::repo::{DISCOVERY_INPUT_FILE_NAMES, DISCOVERY_INPUT_SUFFIXES,
is_discovery_input, discovery_input_globs, discovery_inputs}`
(`repo/discovery_inputs.rs`) is the larger set whose change can alter package
roots or membership: manifests, workspace and build-system markers, and ignore
files, but no lockfiles. A detector that reads a new marker file must add it
there; `every_file_detection_reads_membership_from_is_a_discovery_input` checks
the marker tables.

`RepoInfo.monorepo_standards` lists detected standards with resolved binaries
and confidence. `RepoInfo.monorepo_layers` lists membership layers. Every layer
has one authority, optional orchestrators, provenance, a required `lockfile`
observation, and paths into the canonical `RepoInfo.packages` catalog.
Standalone Poetry, PDM, and Composer lockfiles sit beside the layers in
`RepoInfo.standalone_lockfiles`. See the lockfile pipeline in
[architecture.md](architecture.md#lockfile-observation-pipeline).

The removed `MonorepoTool`, `workspace_tools`, `discovery_sources`, and
`lockfile_match` surfaces must not return. CLI labels use each standard's
stable `spec().label`.

### The empty top-level area

`Package.package_area` is `""` for a package directly under the repository
root, and `area_for_dir` is `""` at the root. There is no `"root"` sentinel; a
real directory named `root` is an ordinary area. Two consequences:

- Never `root.join(package_area)` without skipping `""` first: the join yields
  the root itself, so an area-containment scan claims every path for the
  first top-level package. `package_area_for_dir` already skips it.
- The `(root)` label exists only at CLI render time (`area_display_label`);
  JSON and library values stay `""`. `sniff repo area` prints an empty line and
  exits 0 at the root; `package-area` treats `""` as no result.

## Aggregate projection

`sniff repo --json` projects one captured request into:

- Top-level repository identity.
- CWD-relative facts under `context`.
- One worktree array and one branch array.
- `dirty`, `staged`, `unstaged`, and `untracked` scope buckets containing
  files, source code, documentation, packages, and package areas.
- A lean aggregate Git status; focused commands retain richer detail.

The aggregate excludes network-primary and parameterized commands and performs
no network request.

## Worktrees

`GitInfo.current_worktree` names the observed linked worktree (directory
basename; `None` in the main checkout) for every `GitRequest` preset, from the
open handle and without enumerating worktrees. Evidence builders use it rather
than widening a summary request with `include_worktrees`.

Ordinary aggregate projection reuses worktree metadata and opens zero linked
repositories. Focused inspection may open a registered target to validate it:

- Current/main/linked valid targets are reported.
- A registered target whose directory or `.git` file is absent is stale and
  omitted, matching what `git worktree list` marks as prunable.
- A target whose `.git` file exists but does not open as a repository is
  corrupt and is an error.
- Ahead/behind work follows the focused detail request and does not widen the
  aggregate path.
- `WorktreeInfo`'s counts, dirtiness and `has_conflicts` are `Option`s: `None`
  is "not examined or unknown", and every key serializes. Never render `None`
  as `0`, `false` or "up to date".
- `GitStatusOptions::worktree_prediction` picks the worktrees whose merge with
  the base is predicted (`git-status`: JSON `AllDetailed`, text `Current`,
  compact text `Disabled`). `Current` is dropped before any work when
  `--worktree` selects another checkout. `PreparedGitStatus::current_prediction_requested`
  is what separates "could not tell" from "not asked".
- Each detailed worktree captures its own `ComparisonContext` from its own
  checkout, because it is the merge's destination and may have per-worktree
  configuration. Tips come from the request's one `RefSnapshot`.

Discovery (`git::open::trusted_discover`, behind `repo_root`, `GitRepo::discover`
and every focused helper) matches git for a broken gitfile: gix's upward search
skips a `.git` *file* that points at no repository and keeps walking, so
`reject_skipped_gitfile` turns any `.git` file between the start path and the
repository found (or the filesystem root) into `SniffError::Git("discover", …)`.
Otherwise the enclosing repository would be reported, and a consumer that
bounds writes by it (Darkmatter and Claudine lifecycle hosts) would widen
past the broken checkout. A `.git` *directory* that is not a repository is
still skipped, as git skips it.

## Recent commits

`RecentCommits::collect(&repo, &options)` gathers the set;
`RecentCommits::plain_blocks(&options)` owns the per-commit plain block. The
set-level `to_plain` and `sniff repo recent-commits --plain` are those blocks
joined by one blank line. Every collected commit has a block, so a consumer
that omits no-file commits (Darkmatter's `ctx.recent_commits`) filters on
`commit.files.is_empty()` itself, and takes the blocks rather than splitting
the set output on blank lines, which the verbose layout also uses inside a
block.

## Conflicts and branches

`merge_conflicts_at` observes actual non-zero live-index stages.
`merge_conflicts_with_branch_at` predicts a committed-tip merge through
`ComparisonContext::conflict_paths` (see [architecture.md](architecture.md)).
Prediction uses exact local tips, captured attributes, and safe configuration;
it never fetches, executes external drivers, runs hooks, or reads the live
worktree state as merge input. An invalid merge setting, a driver configured
under a built-in name, a submodule both sides moved apart, or a conflict without
a path is an error.

Branch discovery uses locally known refs by default. Refresh requires explicit
opt-in.

## Per-path tracked state

`GitRepo::tracked_state(&[PathBuf])` classifies canonical absolute paths as
`TrackedState::{Clean, Dirty, Untracked, Ignored, Conflicted, Filtered,
Outside}` (non-exhaustive; one result per input, same order). It never runs a
status walk: one index and `HEAD` tree read per call, then per path an index
lookup, a tree lookup, the gix attribute/exclude stack, and one file read
(after Git's size pre-check). `Clean` is decided by hashing the bytes after
gix's worktree-to-git conversion (`core.autocrlf`, `text`/`eol`), never by
stat alone; `GitRepo::worktree_blob_id(path, bytes)` exposes that hash.
External filter drivers never run: a `filter` attribute makes the path
`Filtered` and `worktree_blob_id` an error. Symlinks are `Dirty`, never
followed. Nonexistent and directory paths outside the index are `Untracked`;
`.git/`, nested repositories, and submodules are `Outside`. Root comparison is
component-wise against the `canonicalize_simplified` root. Bare repositories
fail with `BareRepository`. Code: `filesystem/git/tracked_state.rs`; tests:
`tracked_state_tests.rs`.

## Committed tree snapshot

`GitRepo::committed_tree()` returns a `Send + Sync` `CommittedTreeSnapshot`
that pins `HEAD`'s commit and tree ids from the already-open gix handle
(`into_sync`; each read calls `to_thread_local`). Ref moves after capture do
not change it; a linked worktree pins its own `HEAD`.
`committed_tree_at(commit_id)` pins a commit the caller names (a full hex id
only, parsed with `ObjectId::from_hex`, so no revision parsing runs; an
absent or non-commit object is `SniffError::Git` tagged `"committed tree
at"`); Darkmatter's permission-widening check pins base and head with it.
Unborn `HEAD` is an
empty view (`commit_id()`/`tree_id()` `None`). `read_file("a/b")` returns
`CommittedEntry::{Absent, Blob { bytes, executable }, Symlink { target },
Directory, Submodule { commit_id }}` (non-exhaustive; never follows links;
below a file/link/submodule is `Absent`). `paths()` lists blobs and links in
`git ls-tree -r` order and errors on non-UTF-8 names. Paths are `/`-only on
every OS; `\`, absolute, drive, empty, `.`, `..`, NUL are
`SniffError::InvalidRepositoryPath`. Missing/corrupt objects are
`SniffError::Git`, never `Absent`. Do not build on `head_id()` (it `.ok()`s
errors). No filters, hooks, or subprocesses. Code:
`filesystem/git/committed_tree.rs`; tests: `tests/l1/committed_tree.rs`
(parity against `git ls-tree`/`rev-parse`).

Byte-native comparison inputs (`filesystem/git/repo_contents.rs`, tests
`tests/l1/repo_contents.rs` plus the `entries`/`resolve_commit`/`pin_commit_tree`
cases in `committed_tree.rs`): `entries()` (raw-path `TreeLeaf`s incl.
gitlinks, trees only), `read_file_bytes(&[u8])` (only `/` separates; `\` is a
name byte), `GitRepo::resolve_commit` over `discovery.rs::resolve_commit_base`,
`pin_commit_tree` (typed `ObjectError::{Missing, Unreadable}`),
`pinned_objects()`/`ObjectReader` (`blob_size` via `try_find_header`,
`read_blob`, `blob_id` via `gix::objs::compute_hash`), `pinned_index()` (reuses
`open.rs::read_index` and its panic guard; stage-zero only, conflicted →
`IndexError::Conflicted`, sparse dirs expanded via `collect_tree_leaves`),
`untracked_leaves` (`dirwalk_iter` with the pinned index, `emit_tracked`/
`emit_ignored` off, `recurse_repositories` off; never `index_worktree_status`,
which builds a ToGit resource cache that can run clean filters),
`worktree_capabilities`, and `gitlink_checkout` (opens the nested checkout with
`trusted_open`, reads `head_id` only). Legacy `paths()`/`read_file` keep their
UTF-8 projection and gitlink exclusion.

## Remote snapshots

`RemoteRepoSnapshot` captures provider metadata, default branch, and tree once
per `fetch_report`. Document and CI/CD projections consume the snapshot rather
than refetching the same evidence.

`RemoteTree::available == false` means the fetch failed and absence cannot be
concluded. Truncated provider trees must continue through provider-specific
bounds; continuation work uses its own counter.

The provider modules (`github.rs`, `gitlab.rs`, `gitea.rs`, `bitbucket.rs`)
call the generated endpoint methods, e.g.
`client.list_pull_requests(owner, repo).state(s).await`, which yields
`Result<T, CallError<E>>`. Classify every result through the module's
`REPLIES` (`REPLIES.value(..)` in `remote/envelope.rs`, or `REPLIES.raw(..)`
for a `send_raw` reply), never by hand. Bitbucket `GetSource` declares two
success shapes, so a directory read matches `GetSourceResponse::Directory`
and treats `File` as an error; a file read uses `send_raw`, because a
committed `.json` file would select the `Directory` shape.

Classification rules:

- 401 is per provider; 403 with `x-ratelimit-remaining: 0` or a "rate limit"
  body, and 429, are `RateLimited` with `retry_after` from `Retry-After`
  seconds; 404 is `RemoteApi { 404, "Not found" }`.
- An undecodable 2xx, an interrupted body, and a transport failure are
  status 0 with distinct runtime `Display` text. Never format a header map,
  a raw reqwest error, or a request URL into a message.
- A missing credential sends anonymously, so there is no anonymous retry,
  except GitHub `list_workflow_runs`: a 401/403 to a request whose
  `meta.request.auth` is not `Anonymous` (a `CallError::Api`) is resent once
  as `call.anonymous()`, from a clone of the same call.
- Constructors map `BuildError` to `RemoteInit`; `Default` panics on it.
- Test env-dependent paths with `EnvGuard` + `#[serial]` and clear every
  provider variable (`PROVIDER_CREDENTIAL_VARIABLES` in
  `tests/l1/remote_providers.rs`).

## Focused providers

`FocusedProviderClient` handles exact/list pull-request and CI/CD job queries.
It preserves pagination bounds, host policy, provider flavor/version,
credential scope, and typed errors.

Ambiguous self-hosted hosts are probed anonymously first. Authentication retry
is allowed only after provider identity is established, or when exactly one
host-bound provider credential can disambiguate the challenge. Never send a
global provider token to an unidentified host.

Unsupported provider/version operations fail before provider I/O. Do not
convert malformed, missing, authorization, rate-limit, capability, or transport
errors into empty results.

### Blocking PR-for-branch lookup

`remote::blocking::pull_request_for_branch` (and `_with`, for a prebuilt
client) runs a focused branch query on its own current-thread runtime. Never
call it from inside a Tokio runtime. The `deadline` replaces the client's 5 s
per-request timeout for every request in the lookup. Keep new blocking entry
points on the shared `run_with_deadline` helper.

- Filter by branch server-side (GitHub `head=owner:branch`, GitLab
  `source_branch`, Bitbucket `q=` plus `state=OPEN&state=MERGED`, Forgejo
  `head`). Upstream Gitea has no head filter, so page it with `limit`, because
  Gitea ignores `per_page`.
- Always re-check the branch and source repository locally. GitLab compares
  `source_project_id`, which costs one `projects/{path}` lookup for a fork.
- Derive state per provider (GitLab `opened`/`merged`, Bitbucket
  `OPEN`/`MERGED`, and `merged_at` or Gitea `merged` elsewhere).
  Closed-unmerged, DECLINED, and SUPERSEDED PRs never count.
- Take the Gitea head SHA and branch from the list payload (`head.label`),
  never from the single-PR endpoint, which reports the live branch tip.
- Store the head SHA as received. Bitbucket's 12-character value is a prefix.
- A list 404 is `PrUnavailable::NotFoundOrNotPermitted`, because providers hide
  private repositories behind 404. Only the exact lookup `get_pull_request`
  keeps "404 means absent". `query_pull_requests` still treats a list 404 as
  exhaustion.

### Blocking open-PR listing

`remote::blocking::open_pull_requests` (and `_with`) lists a repository's open
PRs as `OpenPullRequests { pull_requests: Vec<PrSummary>, credentials }`
through the same `run_with_deadline` helper and error contract. Both entry points page through the focused client's private
`pr_list_rows`, which uses `NotFound::Error`; keep new PR list walks on it.

- Filter server-side by the open state (GitHub/Gitea `open`, GitLab `opened`,
  Bitbucket `OPEN`) and re-check locally with the same per-provider state rule.
- A GitLab fork MR names its source project only by ID. Resolve each distinct
  fork once with `projects/{id}`; a 404 there leaves `source_repo: None`
  instead of failing the list.
- Callers match a PR to a local branch on source repository *and* branch.

### Blocking branch head

`remote::blocking::branch_head` (and `_with`) returns `BranchHead { sha,
credentials }`
through the same `run_with_deadline` helper, from the focused client's
`branch_head` request (GitHub singular `git/ref/heads/{branch}`, since the
plural `refs` prefix-matches and can answer an array; Gitea/Forgejo
`branches/{branch}`; GitLab `repository/branches/{branch}`; Bitbucket
`refs/branches/{branch}`).

- The branch goes through `path_segment`, so `/`, space, `?`, `#`, and
  Unicode stay inside one segment. GitLab rejects a raw `/`.
- It uses `NotFound::Error`: a 404 is `NotFoundOrNotPermitted`, never absence.
- The SHA must be 40 or 64 lowercase hex digits, or the lookup is `Other`.
- There is no anonymous retry on any blocking path (of the schematic-backed
  provider modules, only GitHub `list_workflow_runs` has one; the focused
  client has none). A rejected or
  insufficient token is reported, and the caller decides on a fallback.

### Blocking request credentials

`run_with_deadline` installs a `SentLog` on its copy of the client
(`with_sent_log`); `fetch_json` appends the credential selection it made for
every request it sends (`SentWith::Anonymous` or `Key(name)`), from the same
`credential()` call that authenticates the request. There is no second
lookup, and no extra request.

- Success: `RequestCredentials::from_sent` folds the log: empty is `Unknown`,
  all anonymous is `Anonymous`, any key is `Keyed { variables }` (distinct
  names, first-use order). Pages and GitLab fork lookups all count.
- Failure: `classify`'s `key` is the last sent request's key, so
  `NotFoundOrNotPermitted { key }`, `RateLimited`, `CredentialsRejected`, and
  `CredentialsInsufficient` name what was actually sent, including a
  host-bound `SNIFF_*_TOKEN` of a discovered (`ProviderAndHost`) client.
- `RequestCredentials` is plain data (no serde, names only); a consumer that
  persists it (`worktree`'s `CredentialEvidence`) owns its stored shape.
- An empty variable is unset in `credentials::provider_token` and
  `host_bound_provider_token` alike (`token_in`), so it is never sent, never
  hides a later candidate, and never reads as keyed.
- Proven by `l1::branch_head::*credentials*`/`*host_bound*`/`*empty*` (a
  discovered loopback Gitea for the host-bound case) and
  `l1::open_pull_requests::a_paginated_answer_is_anonymous_only_when_every_page_was`
  (a responder sets or removes the token between pages).

### Blocking credentials classification

`focused.rs` splits a 403 while the headers and body are still available;
`blocking::classify` sees only the `SniffError` plus the `key` of the last
request sent (above).

- 429, or a 403 with `x-ratelimit-remaining: 0` or a "rate limit" body, is
  `SniffError::RateLimited` → `RateLimited { authenticated, key }`.
- A 403 with a token whose body names a missing permission or scope is
  `RemoteForbidden` carrying `INSUFFICIENT_CREDENTIALS_MESSAGE` →
  `CredentialsInsufficient { key }`. `classify` keys on that exact text; any
  other 403 carries a different message and becomes `NotFoundOrNotPermitted`.
- 401 is `CredentialsRequired { key: None }` without a token and
  `CredentialsRejected { key }` with one.
- `credentials::provider_token_variables` is the one list of candidate names:
  `provider_token` sends the first set, nonempty one and `credential_env` reports them in
  that order. It differs from schematic's `env_auth` (GitHub order, and
  Bitbucket's `BITBUCKET_TOKEN` versus username/app password).
- No `PrUnavailable` message may carry a token: `client_for_url` never echoes
  the remote URL, whose userinfo may hold one.
