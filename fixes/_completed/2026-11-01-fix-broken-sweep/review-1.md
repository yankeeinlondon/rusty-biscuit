---
$schema: feature-review.yaml
ready: false
findings:
  - id: R1-F1
    priority: high
    description: Targets containing an independent checkout are admitted for cleanup
    result: fixed
  - id: R1-F2
    priority: high
    description: Cron failures can leave two schedules registered
    result: fixed
  - id: R1-F3
    priority: high
    description: An orphaned cron marker can cause an unrelated job to be deleted
    result: fixed
  - id: R1-F4
    priority: high
    description: A disappearing worktree can go unreported in preview and cleanup
    result: fixed
  - id: R1-F5
    priority: high
    description: The toolchain pass makes old artifacts appear recent to the age pass
    result: fixed
  - id: R1-F6
    priority: high
    description: Preview counts a removed subtree again when a later pass selects its parent
    result: fixed
  - id: R1-F7
    priority: high
    description: Directory traversal failures can be reported as completed passes
    result: fixed
  - id: R1-F8
    priority: high
    description: Windows skips the scheduled log when a build is already active
    result: fixed
  - id: R1-F9
    priority: high
    description: Unix accepts unusable size caps until after cleanup has started
    result: fixed
human-review: true
human-review-items:
  - "R1-F1: a target is skipped only when a nested checkout inside it holds Cargo build output (.fingerprint or incremental), not for any nested .git; this keeps the source-only fixture that scripts/ci-build-tests.rs leaves under target/ from stopping sweeps of the whole target"
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: false
created: "2026-12-02T01:08:41+00:00"
spec: 2026-11-01-fix-broken-sweep/spec.md
implemented: true
description: "A **fix** review of `2026-11-01-fix-broken-sweep/spec.md`"
fix: 2026-11-01-fix-broken-sweep/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-02T01:21:26+00:00"
next: 2026-11-01-fix-broken-sweep/review-2.md
---

# Review 1 · Fix broken Cargo sweep

The fix is **not production ready**. Linux cleanup removed a temporary independent
checkout's build cache, and a failed cron removal left two schedules registered
while the installer reported success. Nine findings are ready for repair in the
existing scope. No author ruling or post-cycle decision is needed.

## Findings

### R1-F1 (high) — Targets containing an independent checkout are admitted for cleanup

**Spec authority.** “Separate clones stay outside the checkout scan even when
they have the same remote or are nested under a selected worktree.” The plan
also says to skip an artifact target that contains a checkout. [Specification](./spec.md#keep-cleanup-within-the-selected-scope), [Phase 1 plan](./plan.md#phase-1--resolve-checkout-and-target-scope)

The containment check only considers already known worktrees and the target's
ancestors. I moved the independent checkout from the temporary worktree fixture
under the selected target and added a build cache under it. With the incremental
cap set to zero, the shipped Linux preview included that cache and the shipped
cleanup removed it. On native Windows the same layout was admitted to the shared
preview and run plan. The Windows probe checked admission and left artifacts
in place.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Unix target selection and incremental pass | Independent checkout under `target/` with its own `target/debug/incremental` | Preview credited the cache and cleanup removed it | Skip the containing target and name the checkout |
| R1-F1.2 | Unix `cargo-sweep` handoff for toolchain, age, and size | Same target | All three passes received the containing target | Leave it out of every artifact pass |
| R1-F1.3 | Windows target selection and size pass | Same structure in the native fixture | The containing target was present in the shared plan consumed by preview and cleanup | Skip it in the shared plan |
| R1-F1.4 | Unix and Windows recursive manifest walks outside the selected target | The fixture's independent checkout under `vendor/clone` | Existing fixtures exclude it. The walks stop at a `.git` entry before selecting a nested manifest | Keep that exclusion |
| R1-F1.5 | Unix whole-directory stale cleanup | Stale Cargo-tagged candidate containing an independent checkout | Existing fixture keeps it. The safety check walks the candidate for checkout boundaries before deletion | Keep that protection |

Explicit roots and native Windows build preflight use the same target selection.
Enforce the checkout boundary there so every pass receives the same safe
scope. Limit any new traversal to target trees the command would otherwise
sweep, and reuse its result across passes. The guide already describes the
required containment behavior. [Unix scope and pass handoff](^scripts/sweep_scope.py#L529), [Windows target selection](^scripts/windows-sweep-scope.ps1#L815), [Unix stale-target check](^scripts/sweep-report.py#L548), [Sweep guide](^docs/kache-strategy.md#which-target-directories-it-cleans)

### R1-F2 (high) — Cron failures can leave two schedules registered

**Spec authority.** “Reinstall must leave one managed schedule,” including a
switch between cron and systemd. “If the replacement fails, report the failure
and whether the previous job is still registered.” [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

The Linux installer treats most errors from `crontab -l` as an empty crontab
and ignores failure from `crontab -r`. With the shipped scheduler fixture's
legacy cron entry as the only job, I made each of those commands return a
permission or removal error. In both cases install returned zero, the fake
systemd timer started, and the old cron job remained. If reading the crontab
fails during a switch to cron, the same empty default also discards the
unrelated lines the installer is supposed to preserve if a subsequent write
succeeds.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Cron read, schedule status, and migration to systemd | Existing legacy job; `crontab -l` exits 1 with a permission error | Status says `Not installed` and install starts a second scheduler | Status identifies an unreadable crontab. Migration stops before changes |
| R1-F2.2 | Cron migration to systemd | Only managed rows; `crontab -r` fails | Installer exits 0 and both providers remain | Fail and report the original registration |
| R1-F2.3 | Linux uninstall | Same failed removal | Prints `Removed cron entry`, exits 0, and leaves the cron entry | Return failure and name the surviving entry |
| R1-F2.4 | Cron replacement with unrelated rows | Crontab is readable and a write fails | The nonempty write already uses a checked command. The error reaches the rollback path | Keep the error propagation |
| R1-F2.5 | launchd replacement and Windows Task Scheduler query | Failed launchd bootstrap, Windows task query denied | Existing fixtures surface the failure. Windows distinguishes unreadable task and missing task | Keep those distinctions |

Distinguish the genuine “no crontab” result from other read errors, check the
empty-table removal, and confirm the old provider is gone before activating
the replacement. Preserve a readable provider in status if the other reader
fails. [Cron reader](^scripts/sweep-schedule.py#L340), [Migration](^scripts/sweep-schedule.py#L681), [Uninstall](^scripts/sweep-schedule.py#L823)

### R1-F3 (high) — An orphaned cron marker can cause an unrelated job to be deleted

**Spec authority.** Remove the managed legacy cron command together with its
marker “while preserving other cron jobs.” [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

A marker line alone makes the next non-comment line look owned. In the
controlled crontab, I left the sweep marker and changed its following line to
`10 6 * * * /usr/local/bin/backup`. Switching to systemd returned success and
deleted the backup job.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Cron status ownership | Orphaned sweep marker followed by the backup job | The ownership helper sends the backup command to schedule status as a managed entry | Show no managed sweep command |
| R1-F3.2 | Install with either provider and Linux uninstall | Same two lines | The shared filter deletes both lines. The systemd path did this in the fixture | Remove only the orphaned marker and preserve the backup line |
| R1-F3.3 | Legacy markerless migration | Actual old sweep command and an unrelated entry | The existing fixture removes the old signature and keeps the unrelated entry | Keep both outcomes |
| R1-F3.4 | launchd and Windows Task Scheduler | An unrelated job next to the managed job | Fixed job identifiers restrict these operations to the owned job | Preserve unrelated jobs |

Recognize the supported legacy and current sweep command shapes before
claiming the adjacent line. An orphaned marker can be removed independently.
[Ownership and status](^scripts/sweep-schedule.py#L348), [Migration and uninstall filter](^scripts/sweep-schedule.py#L675)

### R1-F4 (high) — A disappearing worktree can go unreported in preview and cleanup

**Spec authority.** “Report a checkout that disappears or becomes unreadable
after discovery and mark the run or estimate incomplete.” [Specification](./spec.md#use-the-repositorys-current-worktrees)

I used the existing shared-target fixture and removed the linked worktree's
`.git` entry immediately after target discovery. The target and its first
owner were still present. Both preview and run exited zero on Linux and
native Windows. Preview still listed the linked checkout as a user. A
checkout with an absent target can also bypass every per-target check.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Unix preview and status | Shared target; linked user disappears after discovery | Exit 0 and a complete estimate | Name the missing worktree and mark the projection incomplete |
| R1-F4.2 | Unix execution | Same change | `Sweep complete.` and exit 0. Pass revalidation checks only the first owner | Name the missing user and finish incomplete |
| R1-F4.3 | Windows preview and status | Same change in a native fixture | Exit 0 and no incomplete status | Name the missing worktree and mark the estimate incomplete |
| R1-F4.4 | Windows execution | Same native fixture | Exit 0. The pass revalidates only the owner | Name the missing user and finish incomplete |
| R1-F4.5 | Both platforms' absent-target paths | Disappearing worktree whose target was absent at planning | The plan filters out absent targets on Unix, and Windows skips absent targets before revalidation | Check the selected worktree independently of target presence |
| R1-F4.6 | Destructive pass for a distinct target whose owner disappears | Existing separate-target fixture | Unix revalidation reports the removed owner and leaves the target intact. Windows has the same direct owner check | Keep the pre-mutation check |

Check selected worktrees as a separate step at the point preview or execution
uses the plan. Retain per-target identity checks for destructive passes. A
surviving owner can still use the shared target, but the result must disclose
the incomplete scope. [Unix target work and status](^scripts/sweep-report.py#L614), [Unix identity check](^scripts/sweep_scope.py#L641), [Windows preview and execution](^scripts/windows-sweep-policy.ps1#L191), [Windows identity check](^scripts/windows-sweep-scope.ps1#L985)

### R1-F5 (high) — The toolchain pass makes old artifacts appear recent to the age pass

**Spec authority.** Unix sweeps must keep the age, incremental, and size
thresholds and complete the age pass before choosing a capacity cap.
[Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results)

In a dependency-free crate built with the installed Cargo toolchain, I set the
target's access and modification times 40 days back. Real `cargo-sweep 0.8.0`
reported about 6.45 KiB of age-based candidates when run directly. After either
style of the installed-toolchain pass, the same age query reported no savings.
That pass opens the fingerprint data. Cargo sweep derives artifact age from
access times, so merely running the earlier pass changes the next pass's
answer. [Cargo sweep fingerprint implementation](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/fingerprint.rs)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Unix preview | Aged retained-toolchain artifacts; real `--dry-run --installed` before `--time 14` | Direct age estimate was positive. Shipped sweep preview reported no age savings | Keep those aged artifacts in the estimate |
| R1-F5.2 | Unix execution | Reset timestamps; execute real `--installed`, then query the age pass | Age sees no candidates after the toolchain pass, even though it left the artifacts in place | Evaluate age before a tool reads the fingerprints |
| R1-F5.3 | Unix census and incremental discovery | Reset timestamps before each call to `du` or `find` | Both touch directory access times, but the subsequent real age pass still finds candidates | Preserve that behavior |
| R1-F5.4 | Capacity cap and Windows size-only pass | Pass ordering | Unix capacity sees the result of the ineffective age pass. Windows has no toolchain or age pass | Choose the Unix cap after the age pass has had the intended effect. Keep Windows size-only |

Apply the age pass before toolchain inspection in the order shared by
preview and execution, with both still before size capping. Record the order
adjustment and add a temporary real-tool regression that checks that the aged
artifacts are counted and then removed. [Shared pass order](^scripts/sweep-report.py#L730)

### R1-F6 (high) — Preview counts a removed subtree again when a later pass selects its parent

**Spec authority.** “Count overlapping candidates once across the run.” The
acceptance criteria require the fixture to demonstrate this and require the
last-link rule for hard-linked files. [Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results), [Acceptance criteria](./spec.md#acceptance-criteria)

The preview excludes an earlier candidate if a later pass reports the same
path or a descendant. When the later candidate is a parent directory, its
recursive scan includes the already credited child. A real Cargo build script
can create an `OUT_DIR/incremental` directory, and real `cargo-sweep --time`
reports the enclosing `target/debug/build/<hash>` as a candidate. Using the
existing preview fixture to supply those candidate shapes separately from the
age-pass issue, the ledger credited 8 KiB for the first subtree and then 12 KiB
for its parent, including the same 8 KiB again.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F6.1 | Unix incremental then age or old-toolchain accounting | Child first, enclosing Cargo artifact directory second | The scan descends into the already selected child and charges it again | Later pass credits only newly selected entries |
| R1-F6.2 | Unix size-cap estimate and capacity selection | Same parent-child shape passed through the shared scan | The second batch contains prior logical and allocated bytes. Both flows read that batch, and subsequent cap choices read the overstated volume savings | Remove already credited entries before calculating the cap share or projecting capacity |
| R1-F6.3 | Hard-link accounting | Earlier selected link under a parent later selected as a batch, with its other link outside both | The ledger credited 8 KiB after visiting the same entry twice. The outside link still retained those blocks | Count distinct selected links only |
| R1-F6.4 | Same batch, reverse order, and stale targets | Both paths in a batch, parent first across batches, or stale candidate overlapping a protected target | Ancestor-first sorting or the stale protection check rules out these duplicates | Keep those exclusions |
| R1-F6.5 | Execution and native Windows volume reporting | Both passes on the same physical volume | Execution reads actual free space. Windows preview has a single artifact pass scoped to each physical target and uses Cargo's logical estimate | Keep those accounting boundaries |

Exclude already covered paths as the recursive scan visits each entry. Add a
child-first case and a variant where the duplicated child has another hard
link outside the parent. [Allocation ledger](^scripts/sweep-report.py#L380), [Preview accumulation and cap selection](^scripts/sweep-report.py#L658)

### R1-F7 (high) — Directory traversal failures can be reported as completed passes

**Spec authority.** Name an unassessed root, target, or pass and mark incomplete
estimates as such. Record failures and identify passes already applied.
[Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results)

I added an unreadable directory to the existing Linux fixture. Under a target,
`find_incremental` returned an incomplete scan. Preview named the pass and
exited 1, while cleanup listed the pass as applied and returned 0. Under a
configured stale-cache search location, with an aged Cargo marker behind
the denied directory, both entry points silently treated the search as
complete.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F7.1 | Unix incremental cleanup | Permission denial during the real `find` walk | Completion flag discarded. Run reports the pass applied | Identify the path or pass and mark the run incomplete |
| R1-F7.2 | Unix incremental preview | Same target | Names it and marks its projection incomplete | Keep that result |
| R1-F7.3 | Unix orphan marker search for preview and cleanup | Unreadable branch within the configured search depth containing a Cargo marker | Both commands exit 0 without naming the directory | Keep the branch untouched and report it as unassessed |
| R1-F7.4 | Unix stale marker read | A visible, aged `CACHEDIR.TAG` with read permission removed | Both entry points exit 0 without naming the marker or candidate | Leave the candidate in place and report the unreadable marker |
| R1-F7.5 | Unix stale candidate safety after a marker is found | Existing fixture denies a check inside a known candidate | Candidate is kept and reported as incomplete | Keep that result |
| R1-F7.6 | Unix and Windows checkout-manifest scans and Cargo pass result | Unreadable project directory or Cargo reporting an access error | Both scope collectors record traversal errors. A Cargo pass error reaches the respective result handler | Keep the error paths |

Propagate the incremental walk's completeness and report read errors
within the bounded stale-marker search. The callers can continue with
independently assessed paths and avoid calling an unassessed pass applied.
[Incremental search and run](^scripts/sweep-report.py#L228), [Stale target discovery](^scripts/sweep-report.py#L491), [Run completion](^scripts/sweep-report.py#L828)

### R1-F8 (high) — Windows skips the scheduled log when a build is already active

**Spec authority.** Record scheduled results in the existing scheduler logs,
including a deferral and any passes already applied. Preserve a successful
deferral when the run has no outstanding work it could not assess.
[Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results), [Run outcome plan](./plan.md#phase-1--resolve-checkout-and-target-scope)

The public Windows entry point checks for active builds before it creates or
opens the log. The successful early return leaves the previous run as the
last logged outcome. A later Windows guard can also return success after
discovery already recorded an unassessed checkout.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F8.1 | Public Windows run and scheduled task | Active build at startup | The entry point returns 0 before the log is opened | Record the deferral and that no pass ran, then exit 0 |
| R1-F8.2 | Windows run between target passes | First target completes, another checkout failed assessment, then a build appears | The guard logs the completed pass and assigns 0 without consulting the assessment issues | Record the deferral and retain the incomplete exit |
| R1-F8.3 | Linux, WSL2, and macOS runners | Build deferral at startup or after some passes | Linux and WSL2 wrap the engine in the existing log redirection. Launchd supplies the output file before the runner starts. Unix engine reports completed passes and retains an incomplete result | Keep those behaviors |
| R1-F8.4 | Windows status summary | Last scheduled run deferred before the log opened | Last logged outcome can still refer to the preceding run | Read the new deferral record |

Use the same logged outcome for the initial and between-target build checks.
Exercise the initial guard through the public Windows script and check the
log that status reads. I verified both guards by reading the shipped code.
The targeted native deferral probe did not complete over SSH.
[Windows entry point](^scripts/windows-cargo-sweep.ps1#L67), [Windows target loop](^scripts/windows-sweep-policy.ps1#L367), [Windows last logged result](^scripts/windows-sweep-schedule.ps1#L132)

### R1-F9 (high) — Unix accepts unusable size caps until after cleanup has started

**Defect authority.** The shared sweep settings validator accepts a misspelled
unit such as `120bogus`, a realistic error in `SWEEP_MAX_SIZE` or
`SWEEP_HARD_MAX_SIZE`. That lets install persist a cap that the scheduled
command later refuses. A direct temporary-workspace run with either invalid
cap deleted an incremental cache before Cargo sweep rejected the setting.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F9.1 | Unix manual and scheduled policy | `SWEEP_MAX_SIZE=120bogus` under pressure and `SWEEP_HARD_MAX_SIZE=120bogus` on a roomy volume | The same validator accepts both. Real cleanup deletes the incremental cache, then exits 1 when the size pass rejects the cap | Validate both settings before any cleanup |
| R1-F9.2 | Unix schedule install and preview | The same misspelled unit | Install reaches the registrar with the unusable value. Preview reaches Cargo with it if that cap is selected | Reject both at settings load |
| R1-F9.3 | Unix settings compatibility | Missing and empty values, bare MB (`500`), decimal (`1.5GB`), binary (`100MiB`), and whitespace (`1 GiB`, ` 200GB `) | Missing and empty use defaults. Real Cargo accepts all the examples. The wrapper rejects the padded value that passed through on the base branch | Preserve the default and normalize valid Cargo spellings |
| R1-F9.4 | Windows direct, scheduled, and preflight cap | Native numeric `-MaxSizeGB` | A typed, range-checked value is formatted as GB. Existing preflight tests also validate its numeric setting | Keep the native Windows contract |

Share the same cap validation between Unix preview, cleanup, and registration.
Cover both knobs with one table for the validator and a temporary execution
case proving an invalid value leaves earlier-pass artifacts untouched.
[Shared settings parser](^scripts/sweep-report.py#L89), [Settings before discovery and execution](^scripts/sweep-report.py#L1100), [Schedule settings](^scripts/sweep-schedule.py#L868), [Cargo sweep's cap parser](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/cli.rs)

## Verification and input handling

The Linux run of `python3 -B scripts/test-sweep.py -v` passed all 54 cases in
4.087 seconds. Bash syntax checks passed for the six sweep and preflight entry
scripts. I also ran targeted temporary-fixture probes and real Cargo sweep
0.8.0 proofs on Linux, and used the native Windows fixture for scope and late
checkout removal. The original suite's green run
does not exercise the failure shapes listed above. No live cleanup or
schedule changes were part of this review.

| User-observable requirement | Verification and outcome |
| --- | --- |
| Ordered worktrees, explicit roots, aliases, stale registrations, and preflight scope | L1 temporary Git and native CLI argument fixtures cover the main paths. The checkout containment and late disappearance cases fail as described in R1-F1 and R1-F4 |
| Shared external targets, per-volume cap, hard links, and threshold crossing | L1 real directory identities and controlled free-space readings cover sharing and capacity thresholds. Real Cargo and controlled candidate replies expose the ordering and overlap defects in R1-F5 and R1-F6 |
| Bounded stale cleanup and protected paths | L1 temporary Cargo-marked directories cover removal, age, depth, overlap, and safety checks. The earlier marker search omits a read failure in R1-F7 |
| Durable schedules, legacy repair, and migration | L1 scheduler stubs and scheduled command execution cover anchor durability, legacy missing runner, and normal migration. Read and removal failures and an orphaned marker give the results in R1-F2 and R1-F3 |
| Read-only preview, build deferral, partial failure, and older SSH fallback | L1 shell, process, and temporary filesystem fixtures cover the noninteractive boundaries. Source inspection found the initial Windows deferral gap in R1-F8. A real Unix command reproduced the invalid cap in R1-F9 |
| Live scope projection and schedule identification | The recorded read-only Linux run listed both affected worktrees, one shared projection, and the broken registration. The implementation record has WSL2 and Windows runs and partial macOS results. No terminal rendering or keyboard behavior requires an L2 or L3 test |

The loaders consume Git's NUL-delimited worktree list, Cargo metadata JSON,
scheduler responses, and environment settings. An invalid worktree list stops
scope discovery with a location. Invalid metadata identifies the manifest
and field and produces no target from that reply. Optional scheduler state
must distinguish absent data from an unreadable or malformed registration.

| Input boundary | Positive and invalid shapes checked |
| --- | --- |
| Git worktree list, Unix and Windows | Existing fixtures preserve spaces, embedded newlines, lock and detached flags, and unknown attributes. They reject an empty or unterminated stream, a missing or empty first path, and a repeated worktree key |
| Cargo metadata, Unix and Windows | A genuine Cargo result and an empty package array pass. Invalid target paths, absent/null/wrong-type collections, invalid individual package entries, and malformed, duplicate-key, and trailing JSON are exercised at the scope result |
| Loaded systemd D-Bus JSON and unloaded launchd property list | Fixtures distinguish empty command arrays, invalid command and environment fields, duplicate keys, trailing data, and truncated documents. An omitted launchd environment means no explicit overrides. The launchd fixture uses the existing XML registration format |
| Cron adapter and legacy command text | A readable crontab and the genuine missing-crontab result have defined outcomes. Read failure and orphaned marker are the single-field changes in R1-F2 and R1-F3. A blank or comment line is not a command. The successful migration fixture covers a genuine legacy line, the current quoted form, and unrelated content |
| Windows task object and policy settings | Fixtures cover an absent task, a denied task query, missing or empty action fields, and quoted arguments. Unix cap shape and effects are traced through the common validator in R1-F9 |

## Implementation decisions (informational)

Both decision inventories were reconciled against the log and plan. The spec
leaves routine implementation choices open and allows live repair to be
deferred. The plan explicitly keeps the live registrations and target
directories outside the cleanup proof. The following choices and deferrals
need no author decision. Where a choice produced a reproducible defect, the
corresponding finding gives a repair within scope.

- **Checkout selection.** A confirmed missing `.git` entry distinguishes stale
  prunable worktrees from permission failures. Missing explicit roots fail
  before cleanup. A root with no manifest probes the first project on each
  branch plus manifests beside a target. Windows uses the same dot-directory
  pruning as Unix and skips automatic preflight reclaim outside Git.
- **Cleanup safety.** The initial containment check used known checkouts and
  the nearest enclosing checkout to avoid scanning large target interiors.
  R1-F1 gives the required scope correction. Explicit Unix sweeps ask about
  other registered worktrees' output locations to protect them. Unresolved
  protection keeps stale candidates in place. Verified scope exclusions stay
  visible without making the run incomplete. Fresh candidates are kept
  silently. An unreadable initial marker branch was treated as an empty
  search, which R1-F7 addresses.
- **Tool invocation.** Windows preview keeps concise Cargo output, while
  Unix needs candidate paths for allocated-size accounting. Windows passes
  the discovered Cargo executable through the child environment. Windows
  checks for active builds before each size pass without a retry. Unix keeps
  its guard and one directory-race retry, compares allocated incremental
  size, and uses quiet execution while checking the reported target.
- **Preview presentation.** Windows prints the resolved spelling for selected
  paths and Git's spelling for skipped paths. Both platforms list capacity
  only for relevant volumes and show shared target users. Unix removed its
  parallel preview scans and labels proportional cap savings as estimates,
  including when the remaining overage is zero. The long cap row label's
  alignment was left as visual polish.
- **Size settings.** The implementer added Unix cap validation while keeping
  defaults for empty values and the existing integer errors. The actual
  pattern is broader than integer GB values and misses invalid units.
  R1-F9 gives the shared validation repair.
- **Unix schedules.** The Linux log gained an exit marker for cron status.
  Launchd uses an explicit `SWEEP_LOG` when supplied. The old cron marker
  remains recognized. The Unix installer refuses control characters and
  leading or trailing whitespace in scheduler values, and the systemd
  documentation URI was removed. Status shows changed policy settings,
  identifies unresolved inherited settings, and shows explicit Cargo or
  Rust environment overrides.
- **Windows schedules.** Failed registration restores the saved task
  definition when the surviving action changed. Status distinguishes an
  unreadable task from an absent one, shows an empty action as a visible
  startup blocker, and presents Task Scheduler's running, never-run, and
  failure results. Unix adopted the corresponding empty-command
  distinction. The Windows preview shows a different or unknown registered
  cap.
- **SSH transport.** The temporary Windows destination-version delegation
  was superseded by the caller-version bundle. The loader is separately
  testable, bounded by the `cmd.exe` command-line limit, and packaged with
  caller-side Python. Contract markers were introduced when each shipped
  runner and its dependencies adopted the new scope.
- **Documentation.** The guide expanded under its existing heading and
  linked to the installation instructions. It names the install-only
  dependency recipe because lower-level and scheduled calls assume Cargo
  sweep is already present. Older references outside the edited sweep
  sections were left in place.
- **Verification choices.** The Windows fixture started in Phase 1. Tests use
  actual Cargo metadata, a fake cleanup executable where invocation matters,
  controlled Unix scheduler responses, and a throwaway Windows task. The
  in-process Unix metadata injection avoids the macOS SSH stub-launch stall.
  Malformed optional journal rows stay skippable, an omitted property-list
  environment means no overrides, and the Windows preview fixture checks
  file timestamps and directory presence because NTFS can update directory
  timestamps lazily.
- **Completed phase deferrals.** The Windows caller-version bundle, Windows
  Git Bash preflight, WSL2 suite, and live read-only Linux status landed in
  later phases. The scoped tier check and targeted Rust test ran after the
  broader tier check timed out and the narrow recipe rejected its filter.
  The Rust cross-check does not execute the sweep scripts, so platform script
  fixtures supplied that evidence.
- **Remaining verification and rollout.** The log records 20 macOS cases
  that did not complete through SSH because the rig stalled on stub
  executables. Linux exercised the launchd logic with controlled responses.
  The Windows permission-denial assertion was skipped because the elevated
  session could still read the directory. The implementer left the Linux
  and Windows live legacy registrations in place as planned. The Linux
  verification was read-only, and the schedule repairs were exercised using
  temporary data. [Implementation log](./implementation-log.md), [Verification plan](./plan.md#phase-5--document-and-verify-the-four-environments)

## Repair

> **started at:** 2026-12-02T01:21:26+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Targets containing an independent checkout are admitted for cleanup | fixed | Class: a scope admission check that inspects only a path's ancestors and the known checkouts, never what lies beneath it, admits a target tree that contains a foreign checkout's build output. Both platforms now search each physical target once in the shared plan (`nested_checkout`/`_holds_build_output` in `sweep_scope.py`; C# `NestedCheckout`/`HoldsBuildOutput` in `windows-sweep-scope.ps1`). They skip the target as `contains-checkout` when a nested checkout holds a `.fingerprint` or `incremental` directory. Decision: the first repair skipped a target containing any `.git`, which on this host dropped the worktree's own 211.8 GiB target. The cause was the source-only Git fixture that `scripts/ci-build-tests.rs` leaves at `target/debug/.ci-build-wrappers/.../workspace`. The rule was therefore narrowed to checkouts holding output the passes can reach (real cargo-sweep 0.8.0 treats any `.fingerprint` directory as a profile and finds `incremental` anywhere). A source-only checkout has nothing a pass removes. Alternative rejected: change the CI fixture. It keeps a brittle rule, and leftover fixtures stay on existing hosts. Recorded in `human-review-items`. `bash scripts/sweep.sh --dry-run` lists this worktree's target again |
| R1-F1.1 | Unix target selection and incremental pass skip a target containing an independent checkout and name it | fixed | `test_a_target_containing_an_independent_checkout_is_skipped_by_every_pass` uses `target/clone/.git` plus `target/clone/target/debug/incremental` with the incremental cap at 0. For a default preview, a cleanup, and an explicit-root preview it asserts that the skip line names the clone, the cache survives, and no incremental removal runs. It failed 3/3 before the repair |
| R1-F1.2 | Unix `cargo-sweep` toolchain, age, and size handoffs leave the containing target out | fixed | The same test asserts that the fake `cargo-sweep` never receives the containing target in the toolchain, age, or size pass |
| R1-F1.3 | Windows target selection and size pass skip it in the shared plan | fixed | Windows cases `a target containing an independent checkout is skipped in the shared plan` (default and `-RepoRoot` preflight form) and `a nested checkout keeps the target out only when it holds build output` assert the skip and its detail and that the target is absent from `Get-SweepPlan`. A build-script clone and a source-only checkout leave the target admitted. The first case failed on the old script |
| R1-F1.4 | Unix and Windows recursive manifest walks keep excluding a nested clone | clean | `_Collector.walk` and `Search-Manifests` are unchanged and still stop at a `.git` entry. The existing `vendor/clone` exclusion assertions pass on both platforms |
| R1-F1.5 | Unix whole-directory stale cleanup keeps protecting a candidate containing a checkout | clean | `OrphanScan.check` and `_nested_checkout` are unchanged. `test_stale_external_targets_are_removed_once_and_protected_ones_kept` passes. The stale pass calls the planner with `search_contents=False`, only to protect other worktrees' targets |
| R1-F1.6 | Sibling: explicit roots, the Windows build preflight, and every other deletion site use the same admission | fixed | Unix `select_explicit` → `collect_targets` and Windows `-RepoRoot` → `Get-SweepPlan` → `Get-SweepTargets` go through the new check and are covered by the explicit-root and `-RepoRoot` cases above. A grep for `rmtree`, `rm`, `Remove-Item`, `cargo clean`, and `cargo-sweep` in `sweep.sh`, `sweep-host.sh`, `storage-preflight.sh`, and the policy scripts found only planned targets or stale candidates |
| R1-F1.7 | Sibling: a target or nested checkout that cannot be searched is not admitted | fixed | An unreadable directory makes the target `target-unreadable`, listed under `Not assessed` and left out of every pass. Covered by `test_checkout_search_skips_cargo_artifact_subtrees_and_reports_unreadable_ones` and `test_a_nested_checkout_holding_only_fingerprints_keeps_the_target_out` (Linux). Windows cannot show it because the build-win session bypasses deny ACEs, the suite's known skip |
| R1-F1.8 | Sibling: a source-only checkout under a target, such as the CI build fixture, keeps the target swept | fixed | `test_a_target_holding_a_source_only_checkout_is_still_swept` covers this in preview and a real run (the target is listed and the fake cargo-sweep receives it). `test_a_nested_checkout_holding_only_fingerprints_keeps_the_target_out` shows a `.fingerprint`-only clone still skips the target |
| R1-F2 | Cron failures can leave two schedules registered | fixed | Class: a scheduler command's failure is read as an empty or successful result, so a later step acts on a false picture of what is registered. Every scheduler read in `sweep-schedule.py` now separates absent from unreadable, and every removal checks its exit status and reads back before a replacement starts. Trade-off: a host where `cron.allow`/`cron.deny` refuses the user now fails `install-sweep`, because the unreadable crontab might still hold the old job; the review names the permission-error shape as one that must stop migration. A BusyBox `crontab` missing-table message would read as unreadable, which fails closed; no target platform uses BusyBox. `docs/kache-strategy.md` documents the `… unknown: …` status line and the failure reports |
| R1-F2.1 | Cron read failure: status reports an unreadable crontab and migration stops before changes | fixed | `test_an_unreadable_crontab_is_named_and_stops_every_change`: only `crontab -l` exit 1 with `no crontab for` reads as empty, and exit 127 still means cron is unavailable. Status prints `Cron entry unknown: reading the crontab failed: …` beside a readable systemd timer. Install to systemd and a switch to cron both stop before any change, so unrelated lines are kept |
| R1-F2.2 | Failed `crontab -r` during migration to systemd fails and reports the surviving registration | fixed | `test_a_cron_entry_that_survives_removal_blocks_the_timer_and_fails_uninstall` covers a refused `crontab -r` and one that reports success but changes nothing. In both, install re-reads the table, never writes or starts the timer, exits 1, and prints `Registered now: Cron entry loaded` with the runner |
| R1-F2.3 | Linux uninstall with failed removal returns failure and names the surviving entry | fixed | In the same test, uninstall removes each provider independently and prints only what it removed. It reads the registrations back, exits 1, and names the surviving cron entry |
| R1-F2.4 | Checked nonempty cron write keeps reaching the rollback path | clean | The nonempty `crontab -` write still uses the checked command path and reaches rollback (the existing rollback tests pass) |
| R1-F2.5 | launchd bootstrap and Windows task query failures stay surfaced | clean | `test_a_failed_replacement_restores_the_previous_registration` covers the launchd bootstrap failure. The Windows suite asserts a denied task query reads `Unknown \\| Registration unreadable`. `Find-SweepTask` treats only `ObjectNotFound` as absent, and `Unregister` uses `-ErrorAction Stop` |
| R1-F2.6 | Sibling: rollback ignored failed `daemon-reload`, `start`/`stop`, and empty-table `crontab -r` | fixed | `test_a_rollback_names_the_scheduler_state_it_could_not_restore`: each failure is reported, and the timer's running state is confirmed by a fresh query |
| R1-F2.7 | Sibling: a failed `systemctl --user show` read as `not loaded` | fixed | `test_an_unreadable_timer_state_is_named_not_read_as_absent`: status prints `Systemd timer unknown: …`. Uninstall exits 1, names it, and still removes the cron line. A failed `is-active` read stops install before any change |
| R1-F2.8 | Sibling: macOS uninstall ignored a failed `bootout` | fixed | The post-uninstall read-back now catches a surviving launchd job and exits 1 naming it (same uninstall read-back as R1-F2.3) |
| R1-F3 | An orphaned cron marker can cause an unrelated job to be deleted | fixed | Class: ownership is inferred from a line's position next to a marker instead of from what the line contains, so a stray marker hands ownership to an unrelated job; the loose legacy pattern also claimed lookalikes. `is_sweep_cron_command` in `sweep-schedule.py` decides inside `managed_cron_lines`, which status, both install filters, and uninstall share. A marker line is always removed. The next line is owned only when it matches the current `cron_entry` shape or the marked legacy shape taken from `main:scripts/linux-cargo-sweep.sh` (`<sched> /<dir>/scripts/linux-cargo-sweep.sh run <root>...`, unquoted, no shell control characters). Any schedule fields are accepted under a marker, so a user-edited time is still recognized. `docs/kache-strategy.md` states the rule. Covered by `test_a_cron_marker_claims_only_a_sweep_command_shape` (21 subtests, about 1 s) |
| R1-F3.1 | Status ownership does not claim the line after an orphaned marker | fixed | With the marker followed by the backup line, `inspect()` returns `[]` and status shows no `Cron entry`. The same holds with a blank or comment line between them, and for lookalikes under the marker: a `cargo-sweep` binary, `linux-cargo-sweep.sh.bak`, a `sweep.sh` runner, and a current-shape line with `&& backup` appended |
| R1-F3.2 | Install (either provider) and uninstall remove only the orphaned marker and preserve the unrelated job | fixed | For each case above, install to systemd removes only the marker and keeps the backup line. Install to cron does the same and writes exactly one new marker and entry. Uninstall keeps the backup line and prints `Removed orphaned cron marker.` |
| R1-F3.3 | Markerless legacy migration keeps removing the old signature and keeping unrelated rows | clean | `test_cron_migrates_in_both_directions_and_keeps_unrelated_entries` passes; its markerless legacy line has a path with a space |
| R1-F3.4 | launchd and Task Scheduler keep fixed job identifiers | clean | The systemd unit names, the launchd label, and the Windows task name `RustyBiscuit-CargoSweep` are fixed identifiers, so they cannot claim an unrelated job |
| R1-F3.5 | Sibling: the markerless legacy pattern claimed a lookalike such as `echo /a/scripts/linux-cargo-sweep.sh run echo /a` | fixed | It now requires an absolute runner path, schedule `0 4 * * *`, the root equal to the checkout, and no shell control characters. The new test keeps the lookalike through status and uninstall |
| R1-F3.6 | Sibling: genuine sweep lines under a marker must still be claimed | fixed | A current-shape entry in a checkout path with a space and `50%`, and a marked legacy line with two roots, are each removed while the backup line after them stays |
| R1-F3.7 | Sibling: rollback restore ownership | clean | `LinuxSnapshot.restore` writes back the whole saved crontab and makes no ownership decision |
| R1-F4 | A disappearing worktree can go unreported in preview and cleanup | fixed | Class: after discovery, only one representative checkout per target (its first user, and only when the target exists) was checked again, so any other selected member could vanish silently. A shared per-worktree check (`revalidate_checkout` on Unix, `Test-SweepCheckout` on Windows) now covers every selected worktree. It runs in preview, status, and run before and after the passes, and for a target's other users before each pass on it. Each loss is reported once and gives exit 1. `docs/kache-strategy.md` describes the lost-worktree preview line and when the checks run |
| R1-F4.1 | Unix preview and status name a linked user that disappears and mark the projection incomplete | fixed | `test_a_shared_target_user_lost_after_discovery_is_named_and_incomplete` (`--dry-run` and `--status`) asserts exit 1, the checkout note, `used by <primary>, <linked> (missing)`, the issue under `Not assessed:`, and `Estimate incomplete for <linked>`. The shared target is still estimated from the surviving primary |
| R1-F4.2 | Unix execution names the missing user and finishes incomplete | fixed | The same test's run case asserts exit 1, `[checkout] <linked>: the selected checkout no longer exists` under the unassessed list, and no `Sweep complete.`. The surviving first user's passes still ran |
| R1-F4.3 | Windows preview and status name the missing worktree and mark the estimate incomplete | fixed | The Windows case for a shared target user lost after discovery asserts preview exit 1, the checkout note, `(missing)` in the users, `Estimate incomplete for <linked>`, and `Incomplete` in the volume row. Status uses the same `Invoke-SweepPreview` |
| R1-F4.4 | Windows execution names the missing user and finishes incomplete | fixed | The same Windows case's run asserts exit 1, exactly one cargo-sweep call (run from the primary), `checkout lost <linked>`, and `sweep incomplete: ... Completed passes:` |
| R1-F4.5 | Both platforms check a selected worktree whose target was absent at planning | fixed | `test_a_checkout_with_an_absent_target_lost_after_discovery_is_named_and_incomplete` (Unix preview and run) and the Windows absent-target case lose the locked worktree, which has no target. Both assert exit 1 and that the worktree is named |
| R1-F4.6 | Destructive pass keeps its pre-mutation owner identity check | clean | The per-target identity check (`revalidate`/`Test-SweepTarget`) still runs before every destructive pass and now delegates to the shared check. `test_a_checkout_removed_after_discovery_is_left_alone_and_reported` and the Windows `owner-missing` case still pass, and a lost first user is not reported twice |
| R1-F4.7 | Sibling: a Windows build deferral dropped an already detected loss from the exit status | fixed | A Windows deferral now prints `sweep incomplete:` and exits 1 when assessment issues exist, matching Unix. This is asserted in the Windows absent-target case with the build check stubbed to report `rustc`. The logging side is R1-F8 |
| R1-F4.8 | Sibling: the stale-target pass, census, Windows preflight, and status preview consume the plan after discovery | clean | Stale protection uses paths resolved at discovery, which stay protected when a worktree vanishes. The census only reads sizes. The Windows preflight and `windows-sweep-preview.ps1` go through the fixed `Invoke-SweepRun` and `Invoke-SweepPreview` |
| R1-F5 | The toolchain pass makes old artifacts appear recent to the age pass | fixed | Class: a pass that reads build metadata refreshes the access times that later age-based passes, and later sweeps, use to judge how recently an artifact was used. The shared `drive()` in `sweep-report.py` now runs incremental, then age (`--time`), then toolchain (`--installed`), then the size caps, in the one order preview and execution share. The toolchain pass is also wrapped in a restore of the target's `.fingerprint` access and modification times; see R1-F5.5. The restore skips an entry whose modification time has changed, so a concurrent build keeps its newer times. `docs/kache-strategy.md` gives the new order and the reason for it |
| R1-F5.1 | Unix preview counts aged retained-toolchain artifacts in the age estimate | fixed | `RealCargoSweepTests.test_artifacts_past_the_age_threshold_are_estimated_then_removed` (real cargo and cargo-sweep 0.8.0; about 0.26 s; skips with a reason when either tool is absent) builds a crate offline and ages it 40 days. It asserts the shipped preview lists a nonzero `Artifacts older than 14 days` estimate; before the repair the preview showed no age savings |
| R1-F5.2 | Unix execution evaluates age before the toolchain pass reads fingerprints | fixed | The same test then runs the shipped cleanup straight after the preview and asserts the aged `.rlib` is removed. Before the repair the age pass reported `Cleaned nothing` and left it |
| R1-F5.3 | Census and incremental discovery keep not hiding age candidates | clean | Real tools, timestamps reset before each probe: after `du -skc` and the incremental `find`, a real `--time` dry-run still found its 8.75 KiB. Dry runs of `--time` and `--maxsize` do not disturb ages either |
| R1-F5.4 | Unix cap is chosen after the age pass; Windows stays size-only | fixed | The Unix cap is still chosen after the age pass, which now takes effect (`test_each_pass_runs_once_per_physical_target_from_its_owner` asserts the new order). No `.ps1` changed, and the Windows policy stays size-only |
| R1-F5.5 | Sibling: a preview's dry-run toolchain pass reset ages, so the next real sweep found nothing old for 14 days | fixed | Reproduced with an aged target: preview, then run, removed nothing. Now fixed by restoring the `.fingerprint` times in a `finally` after the toolchain pass. The real-tool test runs the cleanup immediately after the preview without re-aging, and fails with the restore disabled |
| R1-F5.6 | Sibling: the toolchain pass scrambled the size cap's oldest-first selection | fixed | In a two-crate workspace aged 10 and 2 days, the cap picked the 2-day crate after `--installed`. With the same restore it picks the 10-day crate again (checked with real cargo-sweep 0.8.0) |
| R1-F6 | Preview counts a removed subtree again when a later pass selects its parent | fixed | Class: when a later pass selects the parent of a subtree an earlier pass already credited, the recursive size scan walks back into that subtree. It counts its bytes and links again, and only exact or descendant raw-string matches were excluded. `Allocation.scan` in `sweep-report.py` now normalizes candidates and skips every entry an earlier pass credited or estimated while walking, cutting off that subtree. The child-first case credits 8 KiB, then only 4 KiB for the enclosing age directory |
| R1-F6.1 | Child-first then parent across passes credits only newly selected entries | fixed | `test_a_later_parent_credits_only_entries_no_earlier_pass_counted` (child, then parent) credited 12288 bytes instead of 4096 before the repair. It passes after an earlier full credit and after an earlier size-cap share |
| R1-F6.2 | Size-cap estimate and capacity selection exclude already credited entries | fixed | `test_an_age_parent_of_a_counted_incremental_cache_feeds_the_cap_only_new_bytes` runs the real `build/<hash>/out/incremental` shape through the whole preview. Before the repair the cap share read `~0.0 B` instead of `~4.0 KiB` and the cap choice was `200GB` instead of `120GB` |
| R1-F6.3 | Hard-link accounting counts distinct selected links only | fixed | `test_a_link_credited_under_a_later_parent_waits_for_its_outside_link`: the selected link is not revisited under its parent, so the parent pass frees nothing for it. Its blocks count only when the outside link is selected |
| R1-F6.4 | Same batch, parent-first, and stale overlap exclusions stay in place | clean | The ancestor-first sort within a batch, the earlier-root check, and the stale-target overlap check are unchanged. All existing overlap tests pass |
| R1-F6.5 | Execution and Windows volume reporting keep their accounting boundaries | clean | Execution reads actual free space and never consults the ledger. The Windows preview still adds one Cargo logical estimate per physical target in `windows-sweep-policy.ps1`, and no `.ps1` changed |
| R1-F6.6 | Sibling: the same candidate spelled with a trailing separator or a `..` segment escaped the overlap checks | fixed | Candidates are normalized with `os.path.normpath`. Spelling subtests in `test_a_later_parent_credits_only_entries_no_earlier_pass_counted` failed with 12288 != 4096 before the repair. Paths are compared as normalized text, which suffices because targets and stale candidates are resolved before cargo-sweep reports paths beneath them |
| R1-F6.7 | Sibling: path-prefix containment confusing `/a/b` with `/a/bc` | clean | `within()` appends a separator before its prefix comparison, the ancestor check compares whole paths, and the dry-run reader compares normalized paths |
| R1-F6.8 | Sibling: per-pass, per-target, cap-share, stale-target, and census totals | clean | Every running total is fed only by the repaired ledger. The census sizes each target once and does not sum across passes |
| R1-F7 | Directory traversal failures can be reported as completed passes | fixed | Class: a traversal's completeness signal is dropped or never produced, so a partial walk is reported as a complete result. Unix run, stale-target search, marker reads, and the manifest check now carry unreadable paths to a named, incomplete result in both preview and run. Windows needed no change (R1-F7.11). `docs/kache-strategy.md` describes the unreadable stale-search and incremental cases |
| R1-F7.1 | Unix incremental cleanup propagates walk incompleteness and marks the run incomplete | fixed | `test_an_unsearchable_directory_leaves_the_incremental_pass_unapplied`: the run keeps `find_incremental`'s completion flag. Found caches are still removed over the cap, but the run logs `[incremental] <target>: not every directory could be searched`, records `incremental-unassessed`, leaves the pass out of `Passes applied`, and exits 1. Before the repair the run exited 0 |
| R1-F7.2 | Unix incremental preview keeps naming the incomplete pass | clean | The same test asserts the preview still names `<target> (Incremental caches)` and exits 1 |
| R1-F7.3 | Unix orphan marker search reports an unreadable branch as unassessed in preview and cleanup | fixed | `test_an_unreadable_stale_marker_search_is_named_and_left_in_place`: an unlistable branch is kept as an uncertain entry (`cannot search for stale targets`), and the aged marker behind it is untouched. Preview and run name it and exit 1; both exited 0 before the repair |
| R1-F7.4 | Unix stale marker read reports an unreadable marker and keeps the candidate | fixed | The same test covers an unreadable `CACHEDIR.TAG`: it is reported as `cannot confirm it is Cargo output` and the candidate stays. A marker that vanishes mid-search is still skipped silently, because absence is not a read failure |
| R1-F7.5 | Stale candidate safety check keeps reporting incomplete | clean | The existing depth-boundary test still passes, and a denied safety check inside a candidate is still reported as uncertain |
| R1-F7.6 | Manifest scans and Cargo pass errors keep their error paths | clean | `_Collector.walk`, `Search-Manifests`, the R1-F1 nested-checkout search (raises, giving `target-unreadable`), and both platforms' Cargo pass results still record their errors. Existing tests pass |
| R1-F7.7 | Sibling: the stale-marker check used `os.path.isfile`, which hides a permission error in a listable but unenterable directory | fixed | It now uses `lstat` and reports `cannot check for a Cargo marker` as uncertain. The existing `guarded/sealed` fixture now asserts that report |
| R1-F7.8 | Sibling: the checkout-scope manifest check had the same `isfile` blind spot | fixed | `test_a_manifest_that_cannot_be_checked_is_named_not_passed_over`: a listable but unenterable project directory holding `Cargo.toml` and `target` records `directory-unreadable`. It was silently passed over before the repair. The scope-root check uses the same probe |
| R1-F7.9 | Sibling: census and stale-removal logging hid unknown sizes | fixed | The census prints `[census] <target>: size could not be read` instead of omitting the target. Stale removal prints `size unknown` instead of `0.0 GiB`. Exit codes are unchanged; these are log lines only |
| R1-F7.10 | Sibling: remaining Unix read sites (allocation ledger, run `du`, fingerprint time restore, anchor check) | clean | `Allocation.scan` already returns completeness and lists unreadable paths, and the run's `du` records `incremental-unreadable`. The fingerprint walk only restores times, and Cargo reports its own read errors. The anchor check treats an unreadable script as outdated, which fails closed |
| R1-F7.11 | Sibling: Windows walks and reads | clean | `Search-Manifests` takes `Cargo.toml` from the directory listing, so a missed manifest implies a recorded listing failure. `NestedCheckout` throws on an unreadable directory, which is recorded. Windows has no incremental or stale-target pass |
| R1-F8 | Windows skips the scheduled log when a build is already active | fixed | Class: an early-exit path ends the run before the outcome recorder is set up, so the record keeps describing a previous run. `windows-cargo-sweep.ps1` now opens the log first and runs inside it through `Invoke-SweepScheduledRun` (`windows-sweep-policy.ps1`). Both build checks write through one `Write-SweepDeferral`. `docs/kache-strategy.md` describes per-platform deferral logging, and `.claude/skills/os/windows-console.md` records that Windows PowerShell 5.1 `Tee-Object -Append` writes UTF-16. Windows suite: 29 passed, 1 known ACE skip. Existing risk, unchanged: the public-script tests start a child `powershell.exe` whose build check sees real `cargo`/`rustc` processes on build-win, so they can defer while another job builds on that rig |
| R1-F8.1 | Public Windows entry point logs the startup deferral and exits 0 | fixed | Windows case `the public script logs a startup build deferral and status reads it as the last outcome` runs the public script with a stub `rustc.exe` running and a log already ending in an earlier `sweep finished`. It now exits 0, logs `Sweep deferred … Completed passes: none`, and never calls cargo-sweep. Before the repair the log still ended in `sweep finished` |
| R1-F8.2 | Between-target guard logs the deferral and keeps an incomplete exit when assessment issues exist | fixed | The between-target guard uses the shared writer. The two in-process deferral cases read the log back: the last outcome is `deferred` with exit 0 without issues, and `incomplete` with exit 1 when a checkout was lost (see R1-F4.7) |
| R1-F8.3 | Linux, WSL2, macOS runners keep logging deferrals | fixed | Linux and WSL2 send all engine output into the log block ending `=== exit N ===`, and launchd points stdout and stderr at the log before the runner starts. The Unix gap found here is fixed in R1-F8.8 and R1-F8.10 |
| R1-F8.4 | Windows status reads the new deferral record | fixed | In the R1-F8.1 case, `Get-SweepLastLoggedResult` and `Get-SweepScheduleSummary` (stub task naming the temp log) report `Last logged deferred …`. The parser itself needed no change |
| R1-F8.5 | Sibling: missing cargo-sweep on Windows threw before the log existed | fixed | Now logs `sweep failed before cleanup: cargo-sweep is not installed at …; run 'just _ensure-cargo-sweep'. Nothing was cleaned.` and exits 1 (tested) |
| R1-F8.6 | Sibling: missing `cargo.exe` for a Windows run threw before the log existed | fixed | Now logs `sweep failed before cleanup: cargo.exe is not on PATH; pass -CargoPath.` and exits 1 (tested) |
| R1-F8.7 | Sibling: an unexpected Windows run error stopped the script with nothing logged | fixed | It is caught and logged as `sweep failed: <message>.` after any completed passes. Tested with a stub plan that throws |
| R1-F8.8 | Sibling: a Unix deferral with assessment issues exited 1 without naming them | fixed | `test_a_build_deferral_after_an_unassessed_part_names_it_and_exits_nonzero` asserts the deferral ends with `These parts were left unassessed:` and the list. It failed before the repair |
| R1-F8.9 | Sibling: dry-run, argument validation, and discovery early exits | clean | Dry-run and preview still write no log (existing public-script test). PowerShell parameter binding rejects bad arguments before the script body runs. Discovery failures were already logged inside the log block |
| R1-F8.10 | Sibling: a Unix failed pass did not list parts already found unassessed | fixed | The orchestrator added the unassessed list to the `Failed` branch of `execute` in `sweep-report.py`. `test_a_failed_pass_after_an_unassessed_part_still_names_it` (an unreadable project directory, then a failed age pass) asserts exit 1, the failure line, and `These parts were left unassessed:` naming the directory. It failed with the branch reverted |
| R1-F9 | Unix accepts unusable size caps until after cleanup has started | fixed | Class: a setting checked by a looser rule than the program that finally uses it is saved or used after irreversible cleanup has begun. `load_settings` in `sweep-report.py` (shared by preview, cleanup, and `sweep-schedule.py` install) now validates both caps with `cargo_size()`, which mirrors cargo-sweep 0.8.0's `human-size` grammar. It runs before discovery, cleanup, or registration and exits 2 with an error naming the variable and quoted value. The grammar was compared with real `cargo sweep --maxsize V --dry-run` across 55 shapes and matches except for the two deliberate overflow refusals in R1-F9.7. `docs/kache-strategy.md` gains an accepted-spellings table and corrects a drifted line: a bare number is MiB, not MB |
| R1-F9.1 | Manual and scheduled policy reject an invalid `SWEEP_MAX_SIZE`/`SWEEP_HARD_MAX_SIZE` before any cleanup | fixed | New engine test: `120bogus` in either knob gives exit 2, the incremental cache survives, and cargo-sweep is never called, for both run and `--dry-run`. Reverting to the old pattern fails it |
| R1-F9.2 | Install and preview reject both at settings load | fixed | New schedule-install test: `120bogus` in either knob exits 2 with no scheduler call. The preview path is covered by the engine test above |
| R1-F9.3 | Valid spellings (missing, empty, bare MB, decimal, binary, whitespace) keep working | fixed | The table test covers both knobs. Missing and empty give the defaults; `500`, `1.5GB`, `100MiB`, and `1 GiB` pass through unchanged. ` 200GB ` is trimmed to `200GB` and installed trimmed (asserted in the service file). A real preview with ` 200GB ` and `1 GiB` ran real cargo-sweep and exited 0 |
| R1-F9.4 | Windows numeric `-MaxSizeGB` contract unchanged | clean | `windows-cargo-sweep.ps1` and `windows-sweep-preview.ps1` declare `[ValidateRange(1, 1000)][int]$MaxSizeGB`, and the policy formats it as `${MaxSizeGB}GB`. No `.ps1` changed |
| R1-F9.5 | Sibling: `SWEEP_TIME_DAYS` values cargo-sweep rejects or overflows were accepted until after the incremental pass | fixed | Values above `u64::MAX // 86400` are refused at load: above u64 cargo-sweep fails, and between the two its unchecked seconds arithmetic wraps. Covered by the day-limit test and the engine test |
| R1-F9.6 | Sibling: `SWEEP_ORPHAN_DAYS` overflow raised in the stale pass after other cleanup | fixed | The same upper limit now applies at load. Covered by the day-limit test |
| R1-F9.7 | Sibling: a bare cap large enough to overflow cargo-sweep's MiB multiplication becomes a 0-byte cap | fixed | Bare numbers above 17592186044415 are refused. In cargo-sweep, 17592186044416 overflows to a 0-byte cap that would empty the target. This and R1-F9.5 are the only deliberate differences from Cargo's acceptance, and the table test covers them |
| R1-F9.8 | Sibling: `SWEEP_MIN_FREE_GIB` and `SWEEP_INCREMENTAL_MAX_GIB` | clean | Their only consumers are Python integer comparisons, so no consumer rejects a value the `[0-9]+` check accepts |
| R1-F9.9 | Sibling: `SWEEP_ORPHAN_DIRS` and `SWEEP_LOG` | clean | The run rejects no value. Install is stricter: it refuses control characters before any scheduler call, and an existing test covers that |
| R1-F9.10 | Sibling: shell entry points reading policy knobs | clean | `sweep.sh`, `sweep-host.sh`, `linux-cargo-sweep.sh`, and `macos-cargo-sweep.sh` read only `SWEEP_LOG` and `SWEEP_STATUS_RENDER`, never a policy knob |
| R1-V1 | Verification harness (outside any finding): `test_the_preview_is_the_same_from_every_launch_directory_and_changes_nothing` compared live readings of the shared temporary volume across three previews | fixed | It failed 1 of 2 suite runs under concurrent `/tmp` writes from other worktrees' builds. The test now pins `volume_usage` through the harness's existing `usage` seam, so the three outputs are compared on what the test asserts. Three consecutive suite runs passed |

### Outcome

**Complete**, in about 1 h 9 min (01:21–02:30 UTC). Nine parent findings: 9 = 9 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row remains open.

One decision needs the author: R1-F1 skips a target only when a nested checkout holds Cargo build output, not whenever it contains any checkout. It is listed in `human-review-items`.

Final verification, run after the last change with no subagent running:

- `python3 -B scripts/test-sweep.py -v` on Linux: 78 tests, 0 failures, 0 skips. No test took 1 s or longer, and the whole suite takes about 6 s.
- The native Windows suite (`scripts/test-sweep-windows.ps1`, run on `build-win` from a copy of `scripts/`): 29 passed, 0 failed, 1 assertion skipped. The skip is the existing unreadable-directory one, because the session bypasses deny ACEs.
- `bash -n` passes for `sweep.sh`, `sweep-host.sh`, `linux-cargo-sweep.sh`, `macos-cargo-sweep.sh`, `storage-preflight.sh`, and `ensure-cargo-sweep.sh`. `py_compile` passes for the four Python files.
- No Rust source changed, and no Rust test reads the changed scripts or docs: the `tools/test-toolkit` references to `docs/kache-strategy.md` are only assertion messages. So no Cargo `just test` or `just lint` tier covers this change, and none was run.
