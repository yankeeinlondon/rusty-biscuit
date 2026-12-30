---
hash: ef46db3751d8e999-f3360b3d03e17c47
last_updated: 2026-10-04
---

# Performance Testing — Worktree

This document defines the worktree-owned performance surfaces for `wt list` and related commands. It scopes what should be benchmarked, what assumptions the benchmarks rely on, and what is intentionally excluded.

## List Status Collection

The first owned cost center is [`list_worktrees`](../../worktree/lib/src/worktree.rs), which produces the status table.

- It lists the worktrees (the answer of `git worktree list --porcelain`, read in-process for a plain repository), resolves the default branch once, and reads every branch tip in one in-process ref read (the answer of `git for-each-ref refs/heads refs/remotes`; see [Git processes](#git-processes)).
- The caption compares the local default branch with its local tracking ref `origin/<default>` (compared like any other pair) and records the tracking tip it read. Its counts also choose the default-branch target, so no `merge-base` question is asked. The library listing path never touches the network; the CLI reads it after its worker's check and fetch (see [Live Remote Head](#live-remote-head)).
- Per-worktree `git status --porcelain` and per-branch comparisons (counted in-process, plus one `git merge-tree --write-tree` when both sides have commits of their own, against the target and, for a branch whose fork parent is another branch, against the parent) are dispatched in parallel via `std::thread::scope`.
- `git status` is passed `-c core.untrackedCache=true`; benchmarks assume a warm untracked-cache so the measurement reflects steady-state behavior rather than the first cold walk.
- The Criterion bench measures this listing through the library pipeline (see [Bench Recipe](#bench-recipe)); subprocess counts are asserted separately with the `count-git` recorder.

## Graph Data Collection

The second owned cost center is graph data collection in the library, [`worktree::graph`](../lib/src/graph.rs). The CLI only converts the gathered facts for biscuit-terminal and renders them ([`git_graph.rs`](../cli/src/commands/git_graph.rs)).

- [`gather`](../lib/src/graph.rs) reads whether the repository is shallow once, then works in three stages, each stage's branches concurrently: it classifies every drawn branch (one `merge-base --is-ancestor` per candidate lane, plus `rev-list --first-parent --parents` and `rev-list --ancestry-path` for a merged branch) and finds its fork (`merge-base`); it builds every branch lane (`log --first-parent`), classifying the lane's boundary (the first commit below it) the same way, so a branch that kept going after its merge is extended through that merge; then it builds the default lane. Each fork, merge, or label commit outside a lane's window costs one `rev-list --first-parent --count`, and a lane's anchors are verified together in one `log --no-walk`. See [git-graph.md](./git-graph.md).
- Each of those Git commands names a **question**, which is answered in-process from the repository's commits (read with `gix`, one reader per gather shared by its threads) and starts no git process. Only when `gix` cannot read the repository, or Git would rewrite parents there (replace refs, a grafts file), does the command itself run. A gather of the graph alone therefore starts no git process; verbose details still run their two `git log` listings. In tests and with the `count-git` feature, every question is recorded in [`worktree::questions`](../lib/src/questions.rs) however it was answered, so a test still pins the question budget below and can still fail one question (`recorder::fail_matching`).
- Graph data is only gathered when the terminal reports inline-image support. On non-image terminals the entire graph-data path is skipped.
- `GitGraph` measures each trimming candidate with the renderer (`GitGraph::plan`). That cost is in the `graph_render` stage, never in `graph_history`, `local_gather`, or the table.

## PR Request

`wt list` makes no PR request of its own. The detached worker every listing launches (see [Live Remote Head](#live-remote-head)) asks for open PRs on every run, beside its live-head check, and the listing waits for both within one budget ([`pull_requests.rs`](../lib/src/pull_requests.rs), [`list/wait.rs`](../lib/src/list/wait.rs)).

- Every stored answer is bound to a digest of `origin`'s URL exactly as `git remote get-url origin` would print it. The listing reads that URL in-process (see [Git processes](#git-processes)), so binding the answer starts no git process.
- The worker's PR half asks whenever it wins the nonblocking lock beside the store, whatever the stored answer's age, under a 10 s deadline (`REFRESH_DEADLINE`). A contender makes no request, so overlapping listings keep at most one PR request in flight. A failure is never stored, and a repository in `~/.wt.json` makes no request.
- The two halves run concurrently, so an ordinary listing waits for the slower of the PR request and the head update (check plus any fetch), never their sum, and never more than 3 s. A stalled PR request now costs the whole 3 s even when the head answers at once; that is the accepted price of showing this run's answer.
- In `--perf`, `origin_lookup` is the origin lookup before the wait. The origin recheck and the stored-answer read after the wait are `pr_cache_read`, a child of the region that spans the wait (see [Runtime `--perf` flag](#runtime---perf-flag)). Neither makes a request, and neither adds to `local_gather`. The PR request runs in the worker; the foreground sees its time only inside `refresh_worker`, and the worker's own report shows it as `pr_request`.

### Before and after: waiting for the PR request

An observation, not a threshold: one quick unauthenticated sample on the macOS development host on 2026-10-02, in the `rusty-biscuit` checkout (`origin` is a public GitHub repository over SSH), with release builds of `wt` from `main` (before) and from this change (after), run back to back with a few seconds between runs. Times are the `--perf` rows of that date ([old row names](#rows-in-older-samples)).

| Build | Run | PR request | `pr gather` | `remote wait` |
| --- | --- | --- | ---: | ---: |
| before | 1 (no usable stored answer) | in the foreground | 82.5 ms | 141.6 ms |
| before | 2–3 (answer seconds old) | none | 4.5–4.9 ms | 119.1–139.1 ms |
| after | 5 runs | every run, by the worker; a new publication each time | 10.1–10.4 ms | 108.0–138.3 ms |

- Asking on every run cost no measurable wait here: GitHub answered the PR request faster than the head check finished, and the two run side by side, so `remote wait` is the head check's time either way.
- **With authentication: not sampled.** No `GITHUB_TOKEN` or `GH_TOKEN` was available on the host when the sample was taken (`sniff` reads only those variables), so the authenticated case has no number. Authentication changes the rate limit, not the request path, so no difference in wait is expected; record one the next time a key is at hand.
- `pr gather` grew by about 5 ms: after the wait the listing runs `git remote get-url origin` a second time, so badges for an `origin` replaced during the wait are never shown.

## Live Remote Head

Every listing with an `origin` checks the remote and, when it differs, fetches the one tracking ref, through the same detached worker that makes the PR request, and waits for both halves up to 3 s ([`remote_update.rs`](../lib/src/remote_update.rs), [`list/wait.rs`](../lib/src/list/wait.rs)).

- `wt list` launches (or adopts) one `wt internal-refresh <main checkout> --attempt <id>` and polls `<repo hash>.remote-head.json`'s `attempt` record and the attempt's completion receipt every 25 ms until the head attempt has an outcome **and** the PR half is resolved (a new PR publication id, or the receipt), or 3 s pass. Work still running at 3 s continues in the background, and the caption says so ("still checking" or "still pulling").
- The local gathers (dirtiness, comparisons, graph, and `-v` history) run on scoped threads *during* the wait, from the branch tips read before it, so an ordinary listing costs the slower of the wait and the local work. After the wait (and after `--ff`, which runs once the local work is joined) the tips are read again; when they differ, or either read failed, the comparisons, graph, and history are gathered once more from the second read, so the output still describes the post-fetch state. A changed-tip run therefore pays for one extra ref-dependent gather (the `regather` stage); dirtiness is measured again only in a checkout `--ff` moved (the `checkout_refresh` stage). The wait's budget limits only the wait: a local gather that takes longer is still finished before rendering. See [the listing docs](./cli/list.md#local-work-during-the-wait).
- The worker's check asks the provider API, then `git ls-remote`, within one 10 s budget (`REMOTE_HEAD_REFRESH_DEADLINE`), and its fetch of `refs/remotes/origin/<default>` has its own 60 s deadline (`FETCH_DEADLINE`). Both kill the whole process tree at the deadline ([`live_remote.rs`](../lib/src/live_remote.rs)), so no worker holds `remote-head.lock` forever.
- `-r`/`--refresh` and `--ff` wait the same way, bounded by `ATTEMPT_MAX_AGE` (75 s) instead of 3 s; in practice by the worker's own deadlines. Every attempt, ordinary or forced, writes its own receipt file (`<repo hash>.refresh-receipt.<attempt id>.json`), so overlapping runs each read their own; the run tries once to delete it as its wait ends, and every worker deletes this repository's receipts older than 75 s before writing its own. A receipt written after its wait ended (the wait timed out, or finished early on a new publication and a finished head) is left for that sweep.
- In `--perf`, the wait and the local gathers are one concurrent region, `remote_and_local`, whose children are `refresh_worker` (launch through outcome or budget), `pr_cache_read`, `local_gather`, and `graph_history` or `verbose_history`. After it come `fast_forward` (`--ff` only), `ref_reread`, `regather` (only when the tips changed or a read failed), `commit`, and `checkout_refresh` (only when `--ff` moved a checked-out branch), each a top-level span of its own. See [Runtime `--perf` flag](#runtime---perf-flag).

### The full-command contract

An ordinary listing costs its fixed steps (parse, origin lookup, ref reread, render), plus the **slower** of the remote wait and the local gathers, plus a `regather` when the tips moved. The bounds below are what the gates hold that to.

| Case | Bound | Gate |
| --- | --- | --- |
| Local gather plus render, worker answering at once | 1 s | `perf_command_sla::perf_full_command_non_image_meets_sla` |
| Ordinary listing, check held by `origin` | 3 s wait plus 1 s | `perf_pr_request::perf_a_held_live_head_check_costs_the_listing_only_its_wait` |
| Ordinary listing, PR request held by the provider | 3 s wait plus 1 s | `perf_pr_request::perf_a_held_pr_request_costs_the_listing_only_its_wait` |
| Ordinary listing, fetch held by `origin` | 3 s wait plus 1 s | `perf_pr_request::perf_a_held_fetch_costs_the_listing_only_its_wait` |
| `-r`, check held by `origin` | 10 s check deadline plus 3 s | `perf_pr_request::perf_refresh_against_a_held_check_reports_within_the_check_deadline` |
| `--ff`, fetch held by `origin` | 60 s fetch deadline plus 3 s | `perf_pr_request::perf_fast_forward_against_a_held_fetch_reports_within_the_fetch_deadline` |

The 1 s bound is no longer the whole command's: spec decision 1 of `2026-09-27-list-freshness-ux` replaced it with a bounded remote wait. The held cases prove the listing never joins its worker: each asserts that the captured `.output()` returned while the worker was still held (the held-check case by the live-head lock, the held-fetch case by the worker process and the gate's run count, the held-PR case by the provider stand-in's still-held request). The deterministic proofs are in `tests/list_prs.rs` (`a_held_live_head_check_holds_the_listing_only_until_its_deadline`) and `tests/list_remote_head.rs` (`a_fetch_still_running_at_the_deadline_is_still_pulling_and_publishes_after_the_listing`).

### Quick sample: the wait and the local gathers overlap

An observation, not a threshold: one quick sample on the macOS development host (Mac16,5, 16 cores, load average about 10 at the time) on 2026-10-03, in the `rusty-biscuit` checkout with 10 worktrees (`origin` is a public GitHub repository over SSH), with a release build of `wt` from the working tree on top of commit `2147b2aa2`, where the gathers first overlapped the wait. No `GITHUB_TOKEN` or `GH_TOKEN` was set, so the API requests were unauthenticated. Stderr was not a terminal, so no graph was gathered. Runs were a few seconds apart; times are the `--perf` rows of that date ([old row names](#rows-in-older-samples)).

| Run | Total | `remote wait ‖ local gather` | `remote wait` | `list gather` | `verbose gather` | `pr gather` / `pr reread` | `unattributed` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wt list`, first after the build | 612.8 ms | 569.7 ms | 563.8 ms | 526.5 ms | — | 5.7 / 5.8 ms | 31.7 ms |
| `wt list`, runs 2–3 | 323.9–344.1 ms | 282.6–301.2 ms | 276.5–295.9 ms | 188.5–196.2 ms | — | 6.0–7.0 / 5.3–6.0 ms | 33.4–35.6 ms |
| `wt list -v`, 2 runs | 404.6–489.6 ms | 351.9–454.1 ms | 345.8–446.4 ms | 186.4–188.5 ms | 174.8–181.2 ms | 4.6–7.5 / 6.1–7.7 ms | 29.5–43.4 ms |

- **The local work is hidden inside the wait.** The group is the wait plus the PR reread (about 6 ms); the 190 ms list gather, and with `-v` the 175–181 ms verbose gather beside it, add nothing. Run sequentially, as before this change, runs 2–3 would have taken about 190 ms longer.
- **No regather happened**: the tips did not move during any run, so none paid for a second gather. A run whose fetch moves a tip pays one more ref-dependent gather, shown as the `regather` row.
- The first run's list gather (526.5 ms) still finished inside its slower wait.

## Git processes

Starting a git process is the dominant cost of the refresh worker and of `wt remove` on Windows: about 47 ms each there, against about 5 ms on macOS (measured 2026-10-05 on `build-win-native` and the macOS development host). So the metadata `wt list`, its worker, and `wt remove` read repeatedly is read in-process with `gix`, and git runs only for work that needs it ([`git_metadata.rs`](../lib/src/git_metadata.rs)):

| Read | Answers the same as |
| --- | --- |
| `origin`'s URL, with `url.<base>.insteadOf` applied | `git remote get-url origin` |
| the default branch (`origin/HEAD`'s target, else `main` or `master`) | `git symbolic-ref refs/remotes/origin/HEAD`, then `git rev-parse --verify` |
| whether a name is a usable branch name | `git check-ref-format --branch` |
| `core.sshCommand` | `git config --get core.sshCommand` |
| a tracking ref's object ID | `git rev-parse --verify --quiet` |
| the commit a branch or tracking ref points at (`wt remove`'s tips) | `git rev-parse --verify --quiet <ref>^{commit}` |
| the common Git directory | `git rev-parse --path-format=absolute --git-common-dir` |
| a checkout's top level, Git directory, and common directory (the refresh worker's check that it runs from a main checkout) | `git rev-parse --path-format=absolute --show-toplevel --git-dir --git-common-dir` |
| the worktree listing of a plain repository (`git::worktree_list*`): main checkout first, linked ones sorted by path as Git sorts them | `git worktree list --porcelain` |
| an index's entries, mode, object ID, stage, and path (`git::staged_entries_*`) | `git ls-files --stage -z` |
| that an object `origin` reported is a commit this repository holds (`wt remove`'s `--force-remote` preflight) | `git cat-file -e <object>^{commit}` succeeding |
| `branch.<name>.remote` and `branch.<name>.merge` | `git config --get` |
| whether `origin` exists at all | `git remote get-url origin` failing with "No such remote" |
| every branch and remote-tracking tip (`RefTips::read_in`, [`listing.rs`](../lib/src/listing.rs)) | `git for-each-ref --format='%(objectname) %(refname) %(symref)' refs/heads refs/remotes` |
| whether the repository is shallow (the graph) | `git rev-parse --is-shallow-repository` |
| the graph's history questions: ancestry, merge bases, first-parent chains and counts ([`graph/topology/commits.rs`](../lib/src/graph/topology/commits.rs)) | `git merge-base [--is-ancestor]`, `git rev-list --first-parent [--count\|--parents]`, `git rev-list --ancestry-path`, `git log --first-parent`, `git log --no-walk`, `git cat-file -e` |

- Each read opens the repository afresh, so a configuration change between two reads (an `origin` replaced while the worker runs) is still seen.
- When `gix` cannot read the repository (an owner it does not trust, a reftable repository), that read runs the git command in the right-hand column instead. The listing and index reads also leave to Git everything but a plain repository, so Git's own wording and spelling stay authoritative: a bare repository, `GIT_DIR`, `GIT_COMMON_DIR`, or `GIT_INDEX_FILE` set, a locked worktree or one Git would mark `prunable`, a relative recorded path, a path Git might quote, a split or sparse index. The commit check answers only "yes" in-process; a "no" is asked of Git, which may still fetch a promisor object.
- A test that acts at a chosen Git call (a `git` shim first on `PATH`) sets `WT_TEST_LIST_THROUGH_GIT` (spelled `worktree::git::TEST_LIST_THROUGH_GIT_VAR`), so the listing and index reads are Git calls again. Only debug builds read it.
- Parity tests in `git_metadata.rs` compare every read with its git command (`listing::repo_tests::ref_tips_read_in_process_match_git_for_each_ref` the ref read). The graph's tests run the classifier and lane builders against both answerers (`graph::tests::with_each_history`), and the CLI's failure-injection graph tests gather every view both ways and require the same facts. A merge base is painted down from both commits in commit-date order exactly as Git's `paint_down_to_common` does, so the two agree on which of several best bases comes first.
- `remote_update::tests::a_fetching_attempt_starts_only_ls_remote_and_fetch` pins a fetching attempt to exactly two git processes.
- `refresh_worker::tests::a_fetching_worker_starts_only_ls_remote_and_fetch` runs the whole worker against a local `origin` ahead of its tracking ref and pins it to exactly two: `ls-remote` and `fetch` (it locates the checkout in-process). The worker runs its PR and head halves on their own threads, which carry the caller's count scope (`git::calls::TaskHandle`), so one scope around the worker counts both.

A clean, merged `wt remove` used to start 36 git processes, then 18, then 10, and now starts 7. Besides these reads, it lists the worktrees once to find both the base checkout and the target. Since a confirmed removal no longer checks the checkout's contents again before deleting it, the only processes left are the report's file inventory (`status`) and three safety-tier reads (`rev-list --left-right --count`, `log`, `for-each-ref --contains`), the second `status` that names files changed after you answered, `worktree remove` of the deleted checkout, and `branch -D`. The CLI test `remove::a_clean_removal_starts_7_git_processes` pins the whole command through `GIT_TRACE`, including that no `git worktree list` runs and exactly two `status` calls do.

A fetching attempt used to start 14 git processes in sequence, 12 of them these reads:

| Same probe, same host | Before | After |
| --- | ---: | ---: |
| worker, Windows | 1021 ms | 425 ms |
| `wt list`, Windows | 1315 ms | 644 ms |

### One process per git call on Windows

The `git` that Windows finds on `PATH` is usually Git for Windows' `cmd\git.exe`, a small launcher that sets up the environment and then starts the real `<prefix>\bin\git.exe` (`mingw64`, or `ucrt64` from Git for Windows 2.56). Going through it costs a second process creation on every call: 100 × `git --version` took 2.6–2.8 s through the launcher and 1.6 s calling the real binary (`build-win-native`, 2026-10-12).

So every git process `wt` starts, and every one its test fixtures start, is built by `git::command()` ([`git/program.rs`](../lib/src/git/program.rs)). [Running Git on Windows](git-for-windows.md) describes which layouts it recognizes and the environment each entry gets; in short:

- On Windows, when `git` on `PATH` is the launcher (`<top>\cmd\git.exe` or `<top>\bin\git.exe`) of an installation with exactly one `<top>\<prefix>\bin\git.exe` (`mingw64`, `ucrt64`, `clangarm64`, or `mingw32`), it starts that binary directly and sets what the launcher would have set: `MSYSTEM`, `PLINK_PROTOCOL=ssh` and `HOME` when unset, and `PATH` prefixed with Git's `<prefix>\bin`, `usr\bin`, and `%HOME%\bin`. Hooks, `!` aliases, `GIT_SSH_COMMAND`, and the transports therefore find the same `sh`, `ssh`, and helpers as before.
- When `PATH` names `<top>\<prefix>\bin\git.exe` itself, it runs that binary with the inherited environment, as plain `git` would; already one process per call.
- Anything else (another layout, a `git.exe` that Windows would find before `PATH`, an `etc\git-bash.config`, which makes the launcher also edit `MSYS`, or any other OS) runs plain `git`, exactly as before.
- `git::program::tests::entries::the_launcher_entry_sees_the_launchers_environment` runs a `!` alias through `git::command()` and the launcher and asserts the environment the alias sees is identical; `the_direct_entry_sees_what_the_found_binary_sees` does the same against the found binary for the direct entry.
- **The first in-process read in a process costs three more process creations unless `EXEPATH` is set.** gix-path finds Git for Windows' system configuration by running `git config -lz --show-origin` (and its system prefix by running `git --exec-path`) through the launcher with a hidden console (launcher, `git.exe`, and `conhost.exe`), once per process, unless `EXEPATH` names the installation, as Git Bash sets it. `wt`'s `main` therefore sets `EXEPATH` to the installation's `<top>` for either entry when neither it nor `GIT_EXEC_PATH` is set (`git::name_installation_for_gix`), and removes it again from every process `wt` starts (`git::forget_installation_hint`), since neither entry sets it. Measured on `build-win-native` (2026-10-13): a `wt list` test with three listings and their workers started 79 processes before, 58 after. The `git::program::tests::entries::*_the_named_installation_is_the_prefix_git_reports` tests check that gix finds the prefix without starting Git and that it matches `git --exec-path`, and the `list_output::a_listing*_never_asks_git_for_its_exec_path` tests trace a real listing (`GIT_TRACE2_EVENT`) with the inherited `PATH`, the launcher first, and the real binary first.

```mermaid
flowchart LR
    wt -->|before| L["cmd\git.exe (launcher)"] --> G["prefix\bin\git.exe"]
    wt -->|"git::command()"| G
```

## Branch Comparisons Within One Listing

A comparison answers three things about a branch and its target: how many commits each has that the other lacks, and whether merging the branch into the target would conflict. The `-> {default}` column, the `-> parent` column, and the caption all need comparisons, sometimes the same one.

`WorktreeList::comparisons_for_run()` returns the [`ListingComparisons`](../../worktree/lib/src/listing.rs) that one listing shares between them. Each pair of commits is worked out once, however many columns, threads, or gathers ask for it, and different pairs are worked out side by side:

| Pair | Git processes |
| --- | --- |
| One side contains the other | none: the counts are read in-process and the merge is known to be clean |
| Both sides have commits of their own | one `git merge-tree --write-tree` |
| Caption, when the default branch is only behind | one `git rev-list --first-parent` for the "N merges" aside |

A repository with replaced or grafted commits, or a shallow clone, is counted by Git instead, because the in-process reader does not apply those.

- **Nothing outlives the listing.** The merge runs the merge drivers your repository configures, so its answer can change without any commit changing. The next `wt list` asks again. A `<repo hash>.json` left in the user cache by an earlier version of `wt` is neither read nor changed.
- **A failure is an answer.** A pair that could not be compared stays unavailable for the rest of that listing, so two columns never disagree.
- **A listing that reads the tips twice** (after a fetch or `--ff`) also reads the repository's settings again. If they are the same, every finished comparison is kept and only moved branches are compared; if a setting such as a merge driver changed, all of them are redone.
- Working-tree dirtiness is measured by `git status --porcelain` in every listing.

### Code that used the comparison cache

The `worktree` library no longer reads or writes a file of comparisons, so the public items for it are gone. Rust code that used them asks Sniff's `ComparisonContext`, which is also what `wt list` does:

| Removed | Use instead |
| --- | --- |
| `compare_cached` | `ComparisonContext::compare` |
| `line_steps_cached` | `ComparisonContext::first_parent_rows` |
| `WorktreeList::load_comparison_cache` | `WorktreeList::comparisons_for_run`, which shares answers within one listing |
| `Cache`, `CacheKey`, `CacheValue`, `cache_path`, `CACHE_FORMAT_VERSION` | nothing: no file is written |

```rust
use sniff::filesystem::git::{ComparisonContext, GitRepo, MergeDirection, MergePolicy, Prediction};

let repo = GitRepo::discover(path)?.expect("a repository");
// `LiveDrivers` may run the configured merge drivers, as `wt list` does.
// Choose `CommittedOnly` when no program but Git may run.
let context = ComparisonContext::capture(&repo, MergePolicy::LiveDrivers)?;
let result = context.compare(branch_id, target_id, MergeDirection::IntoTarget, Prediction::Requested)?;
```

`Comparison` and `MergeState` moved to Sniff too, and are still exported from `worktree::listing`. See [Comparing Two Commits](sniff/docs/sniff-library-architecture.md#comparing-two-commits).

## Verbose Commit Details

The third owned cost center is the verbose commit block rendered by `wt list -v`.

- Verbose details are gathered independently of image support: they render as text on non-image terminals and accompany the graph on image-capable terminals.
- When both graph and verbose data are needed for the current branch, one `gather(..., needs_graph, needs_verbose)` call populates both surfaces from a single `merge-base`.
- The intended Criterion surface benchmarks the verbose-only gather path on a non-image terminal, asserting that exactly one `merge-base` and the expected number of `git log` calls are issued for the current branch.

## Excluded Surfaces

- **Mermaid → SVG → rasterized image rendering** is excluded from worktree-owned benchmarks. That pipeline lives in `biscuit-terminal` / `biscuit-visualized` and is tracked separately.
- Shell startup, argument parsing, and table rendering are not the dominant costs owned by this package and are not targeted here.

## Bench Recipe

The library-owned gather surface is benchmarked with Criterion in [`worktree/lib/benches/list_status.rs`](../lib/benches/list_status.rs). The bench calls the library's listing pipeline, [`worktree::list::gather`](../lib/src/list.rs), against the ambient `rusty-biscuit` checkout with `ListOptions::default()`: no refresh worker, no graph, no `-v` details, no `--ff`, and timings off. It measures the shared local half of `wt list` (parsing, dirtiness, comparisons, the cache save, and a read of the stored remote answers), not the full command: it launches no worker, waits for nothing, and renders nothing. It uses `iter_batched_ref` with a throughput of one element per iteration so the report shows calls/sec.

Run the benches from the package area with:

```sh
just -d worktree bench
```

The HTML report is written to `target/criterion/report/index.html`.

Use the shared baseline workflow to compare before and after a change:

```sh
just -d worktree bench-save   # capture this host's baseline
just -d worktree bench-compare  # compare the current run against it
```

The shared `_bench_preflight` recipe checks battery, memory, and load before running, and `_bench_id` produces a host-derived baseline ID so baselines do not accidentally migrate across machines.

## Measurement Methodology

Criterion benches, the `--perf` runtime diagnostic, and the `perf_*` tests together provide complementary measurement surfaces. The benches cover the library's local listing, `--perf` covers the full CLI pipeline end-to-end, and the `perf_*` tests assert reproducible subprocess-count and wall-clock bounds.

### Runtime `--perf` flag

`wt list --perf` prints a timing report to stderr after the listing. It answers "where did the time of this run go?" by naming each step that ran, how long it took, and how many `git` processes it started.

| Flag | Output after the listing |
| --- | --- |
| `--perf`, `--perf=human` | A tree for people, drawn with biscuit-terminal's `MetricsTree` |
| `--perf=json` | One line, `WT_PERF_JSON {…}`, for programs and tests |

The value needs `=`, so `wt --perf json` reads `json` as a subcommand name rather than as the report format (and fails, since there is no such subcommand). An unknown value such as `--perf=xml` is a usage error (exit code 2). A listing that fails prints no report. Stdout stays empty either way, because the shell wrapper reads it.

#### Who measures what

The measuring belongs to the `worktree` library, not to the CLI. The library's listing pipeline, `worktree::list::gather`, measures itself when `ListOptions::timings` is `true` and returns the result in `Listing::timings`. `wt list --perf` sets that option, adds its own stages (startup and rendering) around the library's, and renders the finished document. The library never prints the report and has no terminal dependency.

```mermaid
flowchart LR
    flag["wt list --perf"] --> opts["ListOptions { timings: true }"]
    opts --> lib["worktree::list::gather"]
    lib --> doc["Listing.timings (scope: library)"]
    doc --> cli["CLI adds startup and render stages"]
    cli --> cmd["Timings (scope: command)"]
    cmd --> human["--perf: MetricsTree on stderr"]
    cmd --> json["--perf=json: WT_PERF_JSON line on stderr"]
    doc --> unit["in-process tests read stages by path"]
    json --> proc["process tests decode the line"]
```

With `timings: false` (the default) the pipeline builds no timing tree, takes no per-step clock reads, counts no `git` calls, and does not ask the refresh worker to time itself. Turning timings on never adds a `git` call, a network request, or a longer wait.

#### Stages

Each step is a `worktree::timing::Stage`. A stage has a stable snake_case **id**, which JSON and tests use, and a **label**, which only the human report shows. Labels may change at any time; ids may not. Only the steps that ran appear.

The listing's stages, in report order (*CLI* marks a stage only the command adds; a library document never contains it):

| Id | Label | Measures |
| --- | --- | --- |
| `startup` | startup | *CLI.* Process start to the listing: argument parsing and terminal detection |
| `read_worktrees` | read worktrees and refs | `git worktree list`, the default branch, the refs, and the fork-origin records |
| `origin_lookup` | origin and API preferences | The origin URL, the `--ignore-api` record, and the API preference |
| `prepare_local` | prepare local inputs | Reading the repository settings that comparisons depend on, and the graph's inputs |
| `remote_and_local` | refresh worker ‖ local reads | Concurrent. The refresh worker and the local reads beside it; only when a wait ran |
| `local_reads` | local reads | Concurrent. The same local reads when no wait ran (no `origin`, or no worker) |
| `refresh_worker` | launch and wait for refresh | Under `remote_and_local`. Launching the worker and following it until both halves end or the budget runs out |
| `worker_launch` | launch worker | Under `refresh_worker`. Spawning the worker, by the listing's own clock |
| `worker_wait` | follow results | Under `refresh_worker`. Polling for the worker's results |
| `pr_cache_read` | PR cache read | Under `remote_and_local`. The origin recheck and the PR store read |
| `local_gather` | local listing facts | Concurrent. Worktree status and branch comparisons |
| `worktree_status` | worktree status | Under `local_gather`. One `git status` per worktree |
| `branch_comparisons` | branch comparisons | Ahead/behind and merge results, including the caption's and the fork tree's |
| `graph_history` | graph history | The commit-history reads the graph is drawn from (image terminals only) |
| `verbose_history` | verbose history | The history reads when only `-v` needs them |
| `shallow_check` | shallow check | Under `graph_history`. Whether the repository is shallow |
| `default_tips` | default-branch tips | Under a history stage. The default branch's local and `origin` tips |
| `focused_merge_base` | focused merge base | Under a history stage. The current branch's merge base |
| `verbose_details` | verbose commit details | Under a history stage. Commit details for `-v` |
| `lane_assembly` | assemble lanes and fork holders | Under `graph_history`. The whole lane-assembly loop, including a repeat after another fork holder is found |
| `fast_forward` | fast-forward | `--ff` only |
| `ref_reread` | ref reread | Reading the refs again after the wait |
| `regather` | regather | Ref-dependent facts gathered again, only when the refs changed or a read failed |
| `commit` | prune records | Pruning the records of deleted branches and removed worktrees |
| `checkout_refresh` | checkout status refresh | Another `git status` for a checkout `--ff` moved |
| `caption_status` | caption status | *CLI.* The caption's status, including any reflog read |
| `display_facts` | prepare display facts | *CLI.* The conversion to table facts |
| `table_render` | table render | *CLI.* |
| `verbose_render` | verbose render | *CLI.* `-v` only |
| `notes_render` | status and preliminary notes | *CLI.* |
| `graph_budget` | graph row budget | *CLI.* Sizing the graph's rows |
| `graph_render` | graph image render (biscuit-terminal) | *CLI.* Laying out and drawing the graph image |
| `final_notes_render` | final notes render | *CLI.* Notes the graph added |
| `write_output` | assemble and write output | *CLI.* Writing the listing to stderr |

Under `regather`, the steps are `prepare_local`, then a `local_reads` region holding `branch_comparisons` beside `graph_history` or `verbose_history`. Dirtiness is not read again there. When both the graph and `-v` need history it is read once, as `graph_history` with a `verbose_details` child; `verbose_history` has no `shallow_check`.

The refresh worker's stages appear only in its own reports (see [Worker reports](#worker-reports)):

| Id | Label | Measures |
| --- | --- | --- |
| `worker_setup` | worker setup | Worker entry until its halves start: checkout, origin, preferences, and receipt target |
| `worker_halves` | PR refresh ‖ head refresh | Concurrent. The two halves |
| `pr_refresh` | PR refresh | The PR lock, the provider request, and the publication |
| `head_refresh` | default-branch refresh | The default-branch check and the optional fetch, with their store work |
| `pr_request` | PR request | Under `pr_refresh`. The provider request, when one was made |
| `head_check` | head check | Under `head_refresh`. The check, by provider API or `git ls-remote`; when the API fails and Git is tried, its time covers both |
| `head_fetch` | head fetch | Under `head_refresh`. The `git fetch`, when the remote differed |

The report on this repository (debug build, 10 worktrees, no image terminal) looks like this:

```text
▌ Performance                                 527.4ms  100%
▌ ├─ startup                                    2.1ms   <1%
▌ ├─ read worktrees and refs  [3 git]          20.0ms    4%
▌ ├─ origin and API preferences  [1 git]        5.4ms    1%
▌ ├─ prepare local inputs  [0 git]              1.5ms   <1%
▌ ├─ refresh worker ‖ local reads  [11 git]   476.2ms   90%
▌ │  ├─ launch and wait for refresh           470.1ms     —
▌ │  │  ├─ launch worker                      500.0µs   <1%
▌ │  │  └─ follow results                     469.6ms   99%
▌ │  ├─ PR cache read  [1 git]                  6.1ms     —
▌ │  └─ local listing facts  [10 git]         296.8ms     —
▌ │     ├─ worktree status  [10 git]          295.4ms     —
▌ │     └─ branch comparisons  [0 git]        270.0µs     —
▌ ├─ ref reread  [1 git]                        7.1ms    1%
▌ ├─ prune records  [0 git]                    13.3ms    3%
▌ ├─ table render                               1.4ms   <1%
▌ └─ …
▌ Refresh worker (diagnostic, measured in the worker): complete      —    —
▌ └─ launch 0 (complete)                                         436.4ms  —
▌    ├─ worker setup                                             286.6ms  —
▌    └─ PR refresh ‖ head refresh                                149.8ms  —
▌       ├─ PR refresh                                            149.7ms  —
▌       │  ├─ PR request                                          89.4ms  —
▌       │  └─ unattributed                                        60.3ms  —
▌       └─ default-branch refresh                                142.3ms  —
▌          ├─ head check                                          60.6ms  —
▌          └─ unattributed                                        81.7ms  —
```

#### Two kinds of children

A span's children are one of two kinds, and the kind decides how they add up.

- **Sequential** children are consecutive parts of their parent. Each shows its share of the parent, and they reconcile to it exactly: `refresh_worker` is `worker_launch` plus `worker_wait` plus a remainder.
- **Concurrent** children ran at the same time inside their parent. They show `—` instead of a share and are never added up, because adding overlapping work counts the same time twice. `remote_and_local` (476 ms) is not the sum of its children (470 + 6 + 297 ms); it is the time from the start of the region until its last task finished.

**Reconciliation.** The top level, and every parent with sequential children, reconciles exactly in integer microseconds:

```text
sum(children) + unattributed − over_attributed = elapsed
```

At most one remainder is nonzero. When the children cover less than the parent, the gap is `unattributed`. The human report hides an `unattributed` row under 1 ms; JSON always carries it. When the children add up to more than the parent, the excess is `over_attributed` and is always shown, because it means overlapping work was recorded as sequential, which is a bug. A parent with concurrent children, or with none, carries zero remainders.

**`git` counts.** `[3 git]` is the number of `git` processes the step started, its children's included, each counted once. A failed spawn is not counted; a `git` that ran and exited with an error is. A count of `0` means "measured, none started"; a step with no count is one whose count is not known (for example `refresh_worker`, whose `git` runs in the worker process).

#### Worker reports

The refresh worker is a separate `wt` process, so its time is not part of the listing's total. With `--perf`, the listing asks the worker to time itself (`wt internal-refresh … --timings`); the worker writes its report into the receipt it already writes, and the listing copies it before deleting the receipt. Reports appear beneath the foreground tree as a labeled diagnostic section, one entry per launch the listing owns. Nothing in the section, its heading included, shows a percentage (`—` instead), because none of it is a share of the listing's total. Otherwise it follows the same rules as the foreground: a launch and each of its parents with sequential children reconcile through an `unattributed` row (hidden under 1 ms) or an always-shown `over-attributed` row, and concurrent children such as the two halves get neither. A forced retry is a second entry and is never added to the first. Waiting for a report never extends the wait: a listing that ends before the worker writes its receipt (an early finish or a timeout) shows that launch as `missing`.

| Status | Meaning |
| --- | --- |
| `complete` | Every owned launch reported both halves |
| `partial` | Some measurements are usable and others are not (for example one half panicked, or one of two launches has no report) |
| `missing` | No report reached the listing |
| `invalid` | The receipt's report did not decode; the receipt's outcome still counts |
| `adopted` | The listing followed another run's attempt and has no report of its own |
| `origin_changed` | `origin` changed during the wait, so every report was suppressed |

The JSON form writes `origin_changed`; the human heading writes `origin changed`.

#### `--perf=json`

`--perf=json` keeps the listing on stderr, then writes an empty line and one compact line:

```text
WT_PERF_JSON {"format_version":1,"scope":"command","total_us":359609,"spans":[…],"unattributed_us":75,"over_attributed_us":0,"worker_reports":[…],"worker_report_status":"complete"}
```

**Framing.** A reader takes the **final nonempty line** of stderr, splitting on LF and dropping a trailing CR (a pseudo-terminal capture ends lines with CRLF), checks that it starts with `WT_PERF_JSON `, and decodes the rest. It never searches earlier text: the listing can show commit subjects, and a subject that happens to read `WT_PERF_JSON {…}` must not be taken for the report. No ANSI codes, carriage returns, or image bytes appear inside the JSON.

**Schema (version 1).** All durations are unsigned integer microseconds of elapsed time, never dates.

| Field | Where | Meaning |
| --- | --- | --- |
| `format_version` | document, worker report | Always `1` |
| `scope` | document | `command` from `wt list`; `library` from `worktree::list::gather` |
| `total_us` | document, worker report | The measured interval |
| `spans` | document, worker report, span `children` | Spans in order |
| `stage` | span | The stage id |
| `elapsed_us` | span | The span's elapsed time |
| `git_calls` | span | Optional; absent means unknown |
| `children_kind` | span | `sequential` or `concurrent`; written even when `children` is empty |
| `unattributed_us`, `over_attributed_us` | document, worker report, span | The remainders; always written, `0` included |
| `worker_reports` | document | One entry per owned launch: `launch_index` (0-based), `attempt_id`, `status`, and an optional `report` holding the worker's own document |
| `worker_report_status` | document | The summary status; absent when no worker was followed |

Every number fits an unsigned 64-bit integer, and the reconciliation holds exactly in that range, never against a clamped value. Two sequential children of `u64::MAX` µs under a 10 µs parent leave an excess no field can hold, so no pair of remainders makes that document valid; one child of `u64::MAX` µs under a 0 µs parent is valid, with `over_attributed_us` of `u64::MAX`. Concurrent children are never summed, so any durations under a concurrent parent are valid.

The writer cannot produce such a document either: `Timings::new` and `WorkerTimings::new` return `TimingsError::Unrepresentable`, naming the span's path, when a duration or an exact remainder exceeds `u64::MAX` µs, so every `Timings` value serializes exactly. `wt list --perf` reports that error instead of a report. A worker that cannot represent its own timings writes its receipt without them, so its outcome still counts and the listing reports that launch's timings as `missing`.

`worktree::timing::Timings::from_json` is the reader, and it rejects: a version other than 1, an unknown stage id, two ordinary siblings with the same id, remainders that do not reconcile (including an excess no field can hold), remainders on a concurrent parent, a `null` in an optional field, and trailing content. Unknown fields are ignored. The worker's report travels in the receipt's optional `durations` member, which leaves the receipt at version 1 (see [the listing docs](./cli/list.md#how-the-wait-knows-both-halves-are-done)).

#### Reading a stage in a test

A span is found by its **path** of stage ids from the top, never by its label. The same stage can appear under two parents (`branch_comparisons` under `local_gather` and under `regather`), and a path tells them apart.

In process, ask the library for timings:

```rust
let options = ListOptions { timings: true, ..ListOptions::default() };
let listing = worktree::list::gather(&repo, &options, &mut |_| {})?;
let timings = listing.timings.expect("timings were requested");
let status = timings.span(&[Stage::LocalReads, Stage::LocalGather, Stage::WorktreeStatus]);
```

Out of process, run `wt list --perf=json` and decode its final line with the helpers in `cli/tests/perf_support/mod.rs`:

```rust
let timings = perf_support::perf_timings(&stderr); // panics on a missing or malformed record
let wait = perf_support::stage_at(&timings, &[Stage::RemoteAndLocal, Stage::RefreshWorker]);
let local = perf_support::local_gather(&timings); // under whichever region ran
```

Never parse the human report. Never add a concurrent region's children together to stand in for one elapsed time.

#### Performance tests and functional tests

- **A performance test** has a `perf_` name, runs serially under `just test-perf`, and may bound a stage's duration or a whole command's wall-clock time.
- **A functional test** never uses timing as evidence, and passes without `--perf`. A test that a listing stopped at its budget proves it with the wait's scripted clock (`list::wait::tests`) and with what the listing printed, not with a duration. A test that work ran proves it with `Listing` facts (`Listing::regathered`, for example) or the `count-git` recorder, not with stage names.
- **A functional test whose worker is held past the wait may shorten that wait.** Waiting out the real 3 s proves nothing more when the held request outlasts any wait, so set `WT_TEST_WAIT_BUDGET_MS` (spelled `worktree_cli::env::TEST_WAIT_BUDGET_VAR`) on the `wt` command, and an ordinary listing waits that many milliseconds instead:

  ```rust
  let output = fixture.wt_command_via_gitea(&gitea)
      .arg("list")
      .env(TEST_WAIT_BUDGET_VAR, "300")
      .output()?;
  ```

  - Only debug builds read it: the `dev` and `test` Cargo profiles that `cargo nextest run` and CI's test archives build. A release build, such as the one `just install` makes, always waits 3 s. The `-r`/`--ff` wait is never shortened.
  - A value that is not a positive whole number panics, so a typo cannot pass silently on the 3 s wait.
  - Keep the wait long enough for whatever must finish inside it. `list_remote_head.rs` uses 300 ms (`HELD_WAIT`) when the worker is held before anything the listing shows could finish, and 1 s (`STEP_WAIT`) when one step must finish first, such as the check before a held fetch.
  - The real wait is proven elsewhere: `commands::list::tests::a_listing_launches_the_real_worker_and_waits_the_real_budgets` pins the release wiring (the real launch, 3 s, and the forced wait), and the performance tests run it end to end. `list_prs.rs`'s `a_held_pr_request_with_nothing_stored_ends_at_the_budget_with_only_the_hint` waits 2.5 s, long enough for its head half to finish inside the wait on a loaded runner. Performance tests never set the variable: the held-worker gates assert that the wait lasted at least 3 s, so a leaked override fails them.
- **A functional test that holds the worker's PR request raises the worker's deadline.** The worker gives up on a request after 10 s, so a held request on a heavily loaded host can end before the test checks that the worker still holds its lock. The stand-in's command builder (`MixedFixture::wt_command_via_gitea`) therefore sets `WT_TEST_REFRESH_DEADLINE_MS` (spelled `worktree_cli::env::TEST_REFRESH_DEADLINE_VAR`) to 60 s, longer than any wait the test or its teardown makes, and the held request ends only when the test releases it. Like the wait override, only debug builds read it, and a value that is not a positive whole number panics.
- **A functional test that runs `wt remove` raises the program check's limit.** `wt remove` gives its check for programs using the worktree 2 s. On a loaded host that can run out, which is a warning, so a run without `--force` exits 3. Set `WT_TEST_USAGE_BUDGET_MS` (spelled `worktree_cli::env::TEST_USAGE_BUDGET_VAR`) to 60 s on the command. Only debug builds read it, and a value that is not a positive whole number panics.
- Tests of the report itself (`perf_flag.rs`, `worktree::timing` unit tests) may read `Timings`; they check its shape and reconciliation, not its speed.
- The human report's layout is tested in two layers. Unit tests in `cli/src/perf/tests.rs` render synthetic trees at a fixed width and check exact rows: shares, remainders under a millisecond, over-attribution, and worker sections of every status. `cli/tests/level2_list_perf.rs` runs the real `wt list --perf` in a tmux pane at 80, 100, and 120 columns against a local `origin`. It checks the structure only, because durations vary: tree connectors, `[n git]` suffixes, percentages on sequential rows, `—` on concurrent and worker rows (the worker heading included), aligned value and share columns, and no wrapped rows.

#### Rows in older samples

The dated samples on this page use the report's row names of their date. Their current stages:

| Older row | Current stage path |
| --- | --- |
| `pre-dispatch` | `startup`, `read_worktrees` |
| `pr gather` | `origin_lookup` |
| `remote wait ‖ local gather` / `local gather` (group) | `remote_and_local` / `local_reads` |
| `remote wait` | `remote_and_local` › `refresh_worker` |
| `pr reread` | `remote_and_local` › `pr_cache_read` |
| `list gather` | `remote_and_local` › `local_gather` (or `local_reads` › `local_gather`) |
| `graph gather`, `verbose gather` | `graph_history`, `verbose_history` under the same region |
| `graph image render` | `graph_render` |
| `checkout status refresh` | `checkout_refresh` |

Run the perf tests with:

```sh
cargo nextest run -p git-wt-cli -E 'test(/perf_/)' --nocapture
```

For contention-free wall-clock measurement of the SLA, run perf tests serially via `just test-perf`.

### `perf_subprocess_counts_meet_sla` (unit test, `cli/src/commands/list/tests.rs`)

Asserts the subprocess-count bounds the optimization guarantees, on a fixture repository with one linked feature worktree:

- `list_worktrees()` resolves the default branch in-process (no `symbolic-ref` process) and reads tips in one in-process ref read (no `for-each-ref` process). Wall-clock is printed for observability; the full-command SLA that subsumes this piece is asserted by the integration test below.
- The base-view `gather` on that fixture starts no git process. Where every branch has only the default lane as a candidate, it asks one `rev-parse` question (the shallow check); per branch, two `merge-base --is-ancestor` (its tip and its lane's boundary), one fork `merge-base`, and one `rev-list` (the boundary's first-parent chain); and one `git log` per branch plus one for the default lane.

### `graph_and_verbose_share_one_merge_base` (unit test, `lib/src/graph/tests.rs`)

Question-count guard for the image-terminal `wt list -v` data-gather path (graph facts + verbose details) on a controlled feature-branch fixture: exactly one merge base, shared by the graph's fork and the verbose details, two `merge-base --is-ancestor` (the branch's tip and its lane's boundary), and zero `rev-parse --short`. The only git processes are verbose's two `git log` listings. Rasterization is excluded (this test never renders).

### `perf_full_command_non_image_meets_sla` (integration test, `tests/perf_command_sla.rs`)

Spawns the built `wt` binary with image-capable env vars removed so the non-image fast path is taken, and asserts the full command (process startup, the worker's check, table rendering, and all git data gathering) meets the 1-second SLA on repeated runs. The fixture's `origin` is a local bare copy in sync with the tracking ref (`MixedFixture::with_local_origin`), so every run launches the worker, which answers from local Git at once, and each run must report "checked just now". A warm-up primes caches, then the best of five timed runs is checked against the 1-second SLA; the best-of-5 minimum (rather than the mean) tolerates parallel-test-execution contention, and a true regression past the SLA fails this gate. Rasterization never runs on the non-image path, so it is excluded by construction.

The wall-clock and subprocess-count output is printed to stderr via `--nocapture`, providing a reproducible result trace. For a contention-free measurement, run perf tests serially via `just test-perf`.

## Ratified SLA Targets

Run the binding performance gates from the package area with:

```sh
just -d worktree test-perf
```

In environments where the local `just` wrapper requires explicit paths, the equivalent command is:

```sh
just --justfile worktree/justfile --working-directory worktree test-perf
```

The first-run and repeated-run gates measure the **`local_gather` stage**, read from `wt list --perf=json` (see [Reading a stage in a test](#reading-a-stage-in-a-test)), not full-command wall-clock. `local_gather` holds nearly all of the listing's own Git work; a full-command bound could pass while `local_gather` itself regresses. The dated tables below call it `list gather`, its name before 2026-10-04. Both gates run on a shared *mixed* fixture (`tests/perf_support/mod.rs`): one `main` checkout plus several divergent branches and several fast-forward and behind-only branches. The mix is deliberate: every listing must start exactly one `merge-tree` per divergent branch and none for the others, and each measured run asserts that count.

The dated tables below are **historical records**: each shows what was measured on its date, against the gates that existed then, and is never rewritten. Several name gates that have since been removed (`perf_list_meets_sla_when_the_pr_request_hits_its_deadline`, which timed a foreground PR request that no longer exists, and `perf_list_meets_sla_with_a_stale_answer_and_a_blocked_refresh`), and their notes describe the listing's behavior on that date. The last table is the current one.

Ratified on 2026-06-17 against the mixed fixture (4 divergent + 3 fast-forward + 3 behind-only worktrees):

| Surface | Test | Achieved best-of-5 | Asserted bound |
| --- | --- | ---: | ---: |
| Warm-cache `list gather` | `perf_cache_warm_list_gather_meets_sla` | 19 ms | 120 ms |
| Cold-cache `list gather` | `perf_cache_cold_list_gather_meets_sla` | 38 ms | 300 ms |
| Ambient checkout, non-image full `wt list` | `perf_full_command_non_image_meets_sla` | 254.20 ms | 1 s |

Re-measured on 2026-09-25 after the list redesign (`2026-09-24-ux-improvements`), same fixture, on the macOS development host, plus the two PR cases in `tests/perf_pr_request.rs`. Every PR request goes to a local proxy stub; nothing leaves the host.

| Surface | Test | Achieved best-of-5 | Asserted bound |
| --- | --- | ---: | ---: |
| Warm-cache `list gather` | `perf_cache_warm_list_gather_meets_sla` | 12.8 ms | 120 ms |
| Cold-cache `list gather` | `perf_cache_cold_list_gather_meets_sla` | 23.6 ms | 300 ms |
| Mixed fixture, non-image full `wt list` | `perf_full_command_non_image_meets_sla` | 55.7 ms | 1 s |
| Network down (connection refused): cold / warm `list gather`, full `wt list` | `perf_list_meets_sla_with_the_network_down` | 21.0 ms / 10.5 ms / 52.9 ms | 300 ms / 120 ms / 1 s |
| PR request stalled until its 300 ms deadline: warm `list gather`, full `wt list` | `perf_list_meets_sla_when_the_pr_request_hits_its_deadline` | 11.6 ms / 359.7 ms | 120 ms / 1 s |

In the stalled case every run's `pr gather` stage was 309–317 ms, and the test asserts it is at least the deadline, which proves the request was made and waited for. A fresh store making no request is an L1 behavior test (`tests/list_prs.rs`), not a timing gate. The Criterion `list_status/warm` bench measured 79 ms per `list_worktrees()` on the ambient `rusty-biscuit` checkout.

Re-measured on 2026-09-26 after stale answers stopped waiting for a request (`2026-09-25-list-remove-performance`), same fixture, on the macOS development host, with `just -d worktree test-perf` run on its own:

| Surface | Test | Achieved best-of-5 | Asserted bound |
| --- | --- | ---: | ---: |
| Warm-cache `list gather` | `perf_cache_warm_list_gather_meets_sla` | 12.5 ms | 120 ms |
| Cold-cache `list gather` | `perf_cache_cold_list_gather_meets_sla` | 25.3 ms | 300 ms |
| Mixed fixture, non-image full `wt list` | `perf_full_command_non_image_meets_sla` | 63.0 ms | 1 s |
| Network down (connection refused): cold / warm `list gather`, full `wt list` | `perf_list_meets_sla_with_the_network_down` | 25.8 ms / 12.8 ms / 63.5 ms | 300 ms / 120 ms / 1 s |
| No stored answer, request stalled until its 300 ms deadline: warm `list gather`, full `wt list` | `perf_list_meets_sla_when_the_pr_request_hits_its_deadline` | 12.7 ms / 366.2 ms | 120 ms / 1 s |
| Stale matching answer, refresh blocked: full `wt list`; every sample's `pr gather` | `perf_list_meets_sla_with_a_stale_answer_and_a_blocked_refresh` | 62.4 ms; 6.7–11.0 ms | 1 s; under 300 ms |

- **The stalled case is now the miss path.** It seeds no store, so its request is a foreground one; `pr gather` was 310–326 ms.
- **The stale gate** points `origin` at a hanging local proxy and seeds a 12-minute-old matching answer for every sample, then checks that the store is still stale afterwards, so a worker that succeeded cannot turn it into a fresh-cache measurement. Each sample must show the stored badge and `PRs as of 12 min ago`.
- **Timing alone cannot prove the parent does not wait.** A 1 s ceiling would still pass a reintroduced 300 ms wait, so the gate also asserts every sample's `pr gather` stays under the request deadline. The L1 tests in `tests/list_prs.rs` prove it deterministically: `a_stale_store_shows_its_badges_at_once_and_a_detached_worker_makes_the_request` and `a_detached_workers_answer_replaces_the_stale_one_on_the_next_list` capture `wt list`'s output, which returns only once every holder of its pipes has exited, while the worker's request is still held unanswered and its lock still taken.
- **Fresh and stale cost the same.** The same run measured a fresh answer at 63.3 ms full command and 6.9 ms `pr gather`, and the stale answer at 62.4 ms. The `pr gather` time is the added `git remote get-url origin` call that binds the stored answer to `origin`; before this change a fresh answer's `pr gather` took 0.03 ms. The spec's measurement before the change was 338 ms for a stale answer against 83 ms fresh on the ambient checkout.

Re-measured on 2026-09-27 after every listing began checking `origin` and waiting for it (`2026-09-27-list-freshness-ux`), same fixture, on the macOS development host, with `just -d worktree test-perf` run on its own (26 passed). The full-command bound is now **1 s for local gather plus render with a worker that answers at once, and 3 s plus that with a stalled worker**; `-r` and `--ff` are bounded by the worker's 10 s check and 60 s fetch deadlines (see [The full-command contract](#the-full-command-contract)).

| Surface | Test | Achieved | Asserted bound |
| --- | --- | ---: | ---: |
| Warm-cache `list gather` | `perf_cache_warm_list_gather_meets_sla` | 12.1 ms | 120 ms |
| Cold-cache `list gather` | `perf_cache_cold_list_gather_meets_sla` | 23.0 ms | 300 ms |
| Mixed fixture with a local `origin`, non-image full `wt list`, worker answering at once | `perf_full_command_non_image_meets_sla` | 143.4 ms | 1 s |
| Network down (connection refused): cold / warm `list gather`, full `wt list` | `perf_list_meets_sla_with_the_network_down` | 22.1 ms / 12.1 ms / 161.4 ms | 300 ms / 120 ms / 1 s |
| No stored answer, request held past its 300 ms deadline: warm `list gather`, full `wt list` | `perf_list_meets_sla_when_the_pr_request_hits_its_deadline` | 13.4 ms / 886.7 ms | 120 ms / 1 s + 300 ms |
| Fresh answer / stale answer with a failing refresh: full `wt list`; every stale sample's `pr gather` | `perf_list_meets_sla_with_a_stale_answer_and_a_failing_refresh` | 154.0 ms / 150.0 ms; 4.1–4.3 ms | 1 s; under 300 ms |
| Check held by `origin`: `remote wait`, full `wt list` (two listings, the second adopting) | `perf_a_held_live_head_check_costs_the_listing_only_its_wait` | 3.00 s, 3.11–3.13 s | [3 s, 3.3 s), 4 s |
| Fetch held by `origin`: `remote wait`, full `wt list` | `perf_a_held_fetch_costs_the_listing_only_its_wait` | 3.00 s, 3.10 s | [3 s, 3.3 s), 4 s |
| `wt list -r`, check held by `origin` | `perf_refresh_against_a_held_check_reports_within_the_check_deadline` | 10.19 s | [10 s, 13 s) |
| `wt --ff`, fetch held by `origin` | `perf_fast_forward_against_a_held_fetch_reports_within_the_fetch_deadline` | 60.20 s | [60 s, 63 s) |

- **Every full-command sample now includes the worker's launch and check.** Fixtures without a live `origin` answer in milliseconds (a local bare copy, or a refused or closed connection), which is the 100 ms rise over the 2026-09-26 figures: the worker is a second `wt` process whose check the listing waits for.
- **The PR-deadline case adds the miss request to the wait.** The foreground request (≤ 300 ms) settles before the worker is launched, so the worker finds the answer and never repeats it; the worker's check then fails at the stub's 400 ms close. Its bound is therefore 1 s plus the request deadline.
- **The held cases prove no join.** The captured `.output()` returns while the worker is still held: the live-head lock is still taken (held check), or the worker process still runs and `upload-pack` has started exactly twice (held fetch). A held check uses `HoldingOrigin` (loopback smart HTTP); a held fetch uses `remote_fixture::UploadPackGate` on a local bare `origin`.
- **`-r` and `--ff` wait for the whole attempt**, so their elapsed time is the worker's own deadline plus about 0.2 s: the transport's whole process tree is killed at the deadline, then the outcome and receipt are published and the listing renders. The `--ff` case has a 90 s nextest termination override in `.config/nextest.toml`, since the default ceiling is 30 s.

Re-measured on 2026-10-02 after the worker began asking for PRs on every run and the listing began waiting for both halves, same fixture, on the macOS development host, with `just -d worktree test-perf` run on its own (30 passed). The bounds are unchanged; the held-PR case is new and the PR-deadline case is gone.

| Surface | Test | Achieved | Asserted bound |
| --- | --- | ---: | ---: |
| Warm-cache `list gather` | `perf_cache_warm_list_gather_meets_sla` | 13.0 ms | 120 ms |
| Cold-cache `list gather` | `perf_cache_cold_list_gather_meets_sla` | 23.3 ms | 300 ms |
| Mixed fixture with a local `origin`, non-image full `wt list`, worker answering at once | `perf_full_command_non_image_meets_sla` | 156.0 ms | 1 s |
| Network down (connection refused): cold / warm `list gather`, full `wt list` | `perf_list_meets_sla_with_the_network_down` | 26.1 ms / 16.0 ms / 178.5 ms | 300 ms / 120 ms / 1 s |
| Fresh answer / stale answer with a failing refresh: full `wt list`; every stale sample's `pr gather` | `perf_list_meets_sla_with_a_stale_answer_and_a_failing_refresh` | 163.4 ms / 163.7 ms; 9.5–10.4 ms | 1 s; under 300 ms |
| PR request held by the provider: `remote wait`, full `wt list` (two listings, the second contended) | `perf_a_held_pr_request_costs_the_listing_only_its_wait` | 3.00 s, 3.12–3.13 s | [3 s, 3.3 s), 4 s |
| Check held by `origin`: `remote wait`, full `wt list` (two listings, the second adopting) | `perf_a_held_live_head_check_costs_the_listing_only_its_wait` | 3.00 s, 3.12–3.14 s | [3 s, 3.3 s), 4 s |
| Fetch held by `origin`: `remote wait`, full `wt list` | `perf_a_held_fetch_costs_the_listing_only_its_wait` | 3.00 s, 3.11 s | [3 s, 3.3 s), 4 s |
| `wt list -r`, check held by `origin` | `perf_refresh_against_a_held_check_reports_within_the_check_deadline` | 10.29 s | [10 s, 13 s) |
| `wt --ff`, fetch held by `origin` | `perf_fast_forward_against_a_held_fetch_reports_within_the_fetch_deadline` | 60.20 s | [60 s, 63 s) |

- **The stale gate's failing refresh now reaches the listing.** Each worker makes two connections (one per half), and the listing waits for both: every stale sample shows the stored badge and `PRs as of 12 min ago (couldn't refresh)`, with no refresh hint. `pr gather` is now the origin lookup, plus the origin recheck and store read after the wait (about 10 ms); its 300 ms bound (`STAGE_SLACK`) guards against a reintroduced foreground request, which a 1 s full-command bound alone would hide.
- **A held PR request costs only the wait.** `FakeGitea::hold` keeps the PR request unanswered while the head answers at once. Both listings return at the 3 s budget with the pending item and the refresh hint, and the provider stand-in has seen exactly one PR request, still held, after both return: the second listing's worker found the lock taken and asked nothing.

Re-measured on 2026-12-30 after `wt list` stopped keeping comparisons between runs, same fixture, on a Linux development host, with `just -d worktree test-perf` run on its own (13 passed). The bounds are unchanged. Every run now starts one `merge-tree` per divergent branch, so the first-run and repeated figures are the same work.

| Surface | Test | Achieved | Asserted bound |
| --- | --- | ---: | ---: |
| First-run `local_gather` | `perf_first_list_gather_meets_sla` | 19.9 ms | 300 ms |
| Repeated `local_gather` | `perf_repeated_list_gather_meets_sla` | 19.0 ms | 120 ms |
| Mixed fixture with a local `origin`, non-image full `wt list`, worker answering at once | `perf_full_command_non_image_meets_sla` | 74.7 ms | 1 s |
| Network down (connection refused): first-run / repeated `local_gather`, full `wt list` | `perf_list_meets_sla_with_the_network_down` | 19.0 ms / 19.3 ms / 100.7 ms | 300 ms / 120 ms / 1 s |

## Graph Stages

`graph_history` (the graph's history reads; `graph gather` in the tables below) and `graph_render` (`graph image render`) appear in `wt list --perf` only when stderr is a terminal and `TERM_PROGRAM` names an image-capable emulator, so `tests/perf_graph_stages.rs` runs `wt list --perf=json` under `script` in a 120×40 pseudo-terminal, emulating Ghostty (other Kitty-protocol emulators wait out a 1 s cursor-position query there). The fixtures are `GraphFixture` in `tests/perf_support/graph.rs`, built through `git fast-import`. A second test, `perf_graph_stages_for_the_observed_sparse_lanes_at_200x60`, runs one more shape at 200×60 and prints each stage's median with its min–max spread. That shape (`GraphFixture::observed_sparse_lanes`) has three long branch lanes with recorded parents, and one of those branches is merged directly into `main` after its parent merged `main` back. The tests assert only that both stages are reported: the graph has no numeric budget, and the full command's 1 s bound (`perf_full_command_non_image_meets_sla`) still applies. Record medians with:

```sh
WT_GRAPH_PERF_SAMPLES=10 just test-perf perf_graph --cargo-profile release
```

Measured on the macOS development host (Apple M4 Max, git 2.55.0), release profile, 10 samples per fixture after one warm-up, medians. *Before* is the graph that drew merged branches as tags; *after* adds first-parent lanes, merge detection, anchors, and the tag-spacing layout (both 2026-09-27):

| Fixture | `graph gather` before | after | change | `graph image render` before | after | change |
|---|---:|---:|---:|---:|---:|---:|
| floor (one commit) | 5.9 ms | 10.5 ms | +4.6 ms | 352.4 ms | 347.0 ms | −1.5% |
| ordinary (3 worktrees, 50 commits, base view) | 20.2 ms | 39.1 ms | +18.9 ms | 351.2 ms | 356.1 ms | +1.4% |
| older essential connections (fork 5,000 and merge 3,000 first-parent commits back, focused view) | 69.5 ms | 126.3 ms | +56.8 ms | 353.3 ms | 351.8 ms | −0.4% |
| multiple selected branches (8 worktrees, 2 merged, base view) | 32.4 ms | 65.3 ms | +32.9 ms | 351.8 ms | 355.2 ms | +1.0% |

- **Gather roughly doubles, by added sequential git calls.** Each `git` spawn costs about 5 ms here. The floor's whole rise is the one added shallow check. Elsewhere the stages run one after another: shallow check, then per branch the `--is-ancestor` check, the two `rev-list` walks for a merged branch, and the fork `merge-base`; then the branch lanes' `log`; then the default lane's `log`, its anchors' `rev-list --count` calls (concurrent), and the one verifying `log --no-walk`. Before, a branch cost one `merge-base` and one `log`, concurrently. The older-connections fixture adds the most, because its merge's `rev-list` walks and its anchor counts cross thousands of commits.
- **Render is unchanged within noise.** It is dominated by about 350 ms of fixed cost that exists only in a pseudo-terminal: terminal detection waits for answers that never come (compare every row with the floor). A second layout pass runs only when two tags collide, and stays below that noise.
- **The full-command gates still pass** (`just -d worktree test-perf`, 2026-09-27), including `perf_full_command_non_image_meets_sla`, which never gathers a graph.

A later change (2026-09-28) made tag spacing collision-driven and let a later lane's direct merge win over an earlier lane's indirect containment. Same host, command, and profile, 10 samples, median (min–max):

| Fixture | Size | `graph gather` before | after | `graph image render` before | after |
|---|---|---:|---:|---:|---:|
| observed sparse lanes | 200×60 | 61.0 ms (58.8–70.3) | 75.2 ms (73.8–85.6) | 351.4 ms (350.0–357.8) | 348.4 ms (341.7–351.6) |
| floor | 120×40 | 10.9 ms | 10.9 ms | 341.8 ms | 344.4 ms |
| ordinary | 120×40 | 38.9 ms | 41.1 ms | 345.8 ms | 347.6 ms |
| older essential connections | 120×40 | 130.9 ms | 135.4 ms | 347.6 ms | 344.0 ms |
| multiple selected branches | 120×40 | 64.1 ms | 65.3 ms | 348.6 ms | 346.3 ms |

- **Gather rises 14 ms on the observed shape**, and the ranges do not overlap. The branch its parent contains only indirectly is now also checked against `main`, which merged it directly, and that merge's anchors are then placed on the default lane. The other fixtures moved within noise.
- **Render is unchanged.** None of these fixtures has colliding tags (the observed shape's `main` and `origin/main` share one commit), so each is laid out once.

A later change (2026-09-28) draws a branch that kept going after its merge as one lane: each branch lane's boundary is classified, and while another lane merged it directly, the lane is extended through that merge and the next older boundary is classified. Same host, command, and profile, 10 samples, two runs each, median (min–max). *Before* is the envelope of two runs before the change:

| Fixture | Size | `graph gather` before | after, run 1 | after, run 2 | `graph image render` after |
|---|---|---:|---:|---:|---:|
| floor | 120×40 | 9.8–14.1 ms | 10.6 ms (10.2–10.6) | 11.1 ms (10.2–12.9) | 346.0 / 349.3 ms |
| ordinary | 120×40 | 38.7–54.9 ms | 54.2 ms (52.5–56.5) | 52.1 ms (48.8–54.6) | 354.1 / 350.1 ms |
| older essential connections | 120×40 | 123.5–140.4 ms | 177.2 ms (174.6–179.3) | 175.3 ms (163.3–184.1) | 351.9 / 349.6 ms |
| multiple selected branches | 120×40 | 59.6–72.6 ms | 74.0 ms (69.2–75.9) | 72.1 ms (68.6–81.0) | 352.5 / 351.4 ms |
| observed sparse lanes | 200×60 | 74.9–88.8 ms (one run) | 112.2 ms (103.4–118.5) | 109.5 ms (102.5–181.1) | 357.0 / 356.6 ms |

- **Call budget.** An ordinary unmerged lane whose boundary is an ordinary fork pays at most **2** extra Git calls when the lane is shorter than its 5-commit window (`merge-base --is-ancestor` and one `rev-list --first-parent --parents`), and at most **3** otherwise (plus `rev-list --ancestry-path`, skipped when the boundary is on the candidate's first-parent chain), plus one more `--is-ancestor` for each candidate lane tried before the one holding the boundary. Each merge the walk accepts adds a fixed number of calls; no call is made per historical commit, and each boundary is classified once per gathering. `perf_subprocess_counts_meet_sla` pins the exact counts.
- **Floor and ordinary stay inside the earlier envelope**; ordinary sits near its top, which is the two added calls per lane.
- **Older essential connections rises about 40 ms.** Its one lane is merged, so its boundary, 5,000 first-parent commits down `main`, is classified. That classification's `rev-list --first-parent --parents` walks those commits inside Git: one call, a long walk.
- **Observed sparse lanes rises about 30 ms.** `fix/wt-ux` now accepts one merge, which re-reads its window and classifies the next boundary, and every lane classifies its boundary. Git calls in the base view go from 24 to 40 (`log` 5 → 11, `rev-list` 10 → 16, `merge-base --is-ancestor` 4 → 8; `merge-base`, `for-each-ref`, and `rev-parse` unchanged), and the incomplete-history notice this shape used to show is gone.
- **Render is unchanged**, and every full-command SLA test still passes (`just -d worktree test-perf`, 30 passed).

A later change (2026-10-12) answers the gather's history questions in-process ([Git processes](#git-processes)), so a graph gather starts no git process; the questions and the facts are unchanged. Same host and command, release profile, 10 samples, median (min–max). *Before* is the previous table's run 1:

| Fixture | Size | `graph_history` before | after |
|---|---|---:|---:|
| floor | 120×40 | 10.6 ms | 0.41 ms (0.33–0.55) |
| ordinary | 120×40 | 54.2 ms | 1.4 ms (1.2–1.7) |
| older essential connections | 120×40 | 177.2 ms | 60.2 ms (48.8–79.5) |
| multiple selected branches | 120×40 | 74.0 ms | 3.4 ms (2.9–3.8) |
| observed sparse lanes | 200×60 | 112.2 ms | 3.1 ms (3.0–3.7) |

- **The cost is now commit reads, not process starts.** Older essential connections keeps the most, because classifying its boundary 5,000 first-parent commits down `main` reads that chain and paints merge bases across it; Git did the same walk inside one process.
- On Windows, where a git process costs ~25–47 ms, the saving per gather is that much per question: `graph::tests::fork_origin_cutoff_matrix`, 19 gathers, went from 7.2 s to 1.1 s on `build-win-native`.

## `git status` Cost (Investigated, Not Changed)

`wt list` runs one default `git status` per worktree, in parallel. On the ambient `rusty-biscuit` checkout (13,013 tracked files, APFS, 2026-09-25) each took about 30 ms of wall time but about 0.22 s of system CPU:

| `git status` variant | Wall time | System CPU |
| --- | ---: | ---: |
| `--untracked-files=all` (used by `wt remove`, which must list every file) | 80 ms | 0.25 s |
| default, untracked folders collapsed (used by `wt list`) | 30 ms | 0.22 s |
| `--untracked-files=no` | 20 ms | 0.19 s |
| default, with `core.preloadIndex=false` | 150 ms | 0.09 s |

- The system CPU is the kernel checking every tracked file for changes. `core.preloadIndex` spreads that over threads, roughly doubling the CPU to cut the wait; turning it off trades 0.13 s of CPU for 120 ms of wall time, the wrong trade for an interactive command.
- Only a file-system watcher avoids checking every file. Git's own (`core.fsmonitor`) runs a daemon per worktree and exists only on macOS and Windows; on Linux it needs Watchman plus a hook.
- Ruled 2026-09-25: no watcher and no daemon. The wall time is already small, and the status flags are unchanged.

No comparison is kept between listings, so a repeated run does the same comparison work as the first one; the first-run gate differs only in starting with empty stores. Bounds are looser than the ratified measurements so ordinary host variance does not fail CI, yet tight enough to catch regressions that reintroduce serial branch comparison or start a process per count. Deterministic assertions of how many comparisons and processes a listing needs live in the recorder-backed unit tests.

## Track 2 — Aspect Ratio (Parked)

Not active work. Recorded so the investigation is not lost if it recurs.

- **Observation history:** earlier `wt --perf` runs rendered the git-graph image squished or too tall in some worktrees but correct in others with the same binary. Current runs render correctly, so the issue appears intermittent or already resolved.
- **Confirmed rendering path:** `wt` -> `biscuit_visualized::components::mermaid::MermaidDiagram` (display: cells to pixels via `term.cell_size()`, terminal image protocol through biscuit-terminal's `TerminalImage`) -> `biscuit_visualized::mermaid` (`MermaidDiagram` / `MermaidRenderer`) for SVG generation and rasterization.
- **Likely origin if it recurs:** the terminal/raster path preserves aspect ratio. Mis-proportion would originate in `mermaid_rs_renderer::compute_layout` at `biscuit-visualized/src/src/mermaid/render.rs:223-225`, which can produce a near-square or padded canvas for small gitGraphs.
- **Measured clue:** broken cached gitGraph PNGs were near-square (`h/w` about `0.9-1.3`) and small; healthy graphs were wide and short (`h/w` about `0.25-0.45`). Branches further behind `main` get more horizontal commits, making them wider and less likely to show the issue.
- **Candidate fix:** in biscuit-visualized, re-fit the SVG canvas to its content bounding box before rasterizing at `raster/png.rs::render_tree_to_pixmap`. That covers both the at-width and scale rasterization entry points. A content-bbox crop normalizes dead space but does not widen an intrinsically near-square small graph; making small graphs always wide is a separate layout-level change.
- **Cache note:** bump the cache backend id (`MERMAID_BACKEND`) on any rendering-cache-affecting change.