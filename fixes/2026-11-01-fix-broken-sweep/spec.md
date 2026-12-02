---
kind: fix
name: fix-broken-sweep
created: 2026-12-01
status: finalized-spec
area: repo
reviewed: true
reviewed-by: "codex/default"
reviewed-on: "2026-12-01"
review-iterations: 0
clarified: false
implemented: true
ready: false
needs-rulings: false
implemented-by: "claude/opus"
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Make Cargo sweep cover linked worktrees and survive their removal

## What broke

On December 1, 2026, `build-linux` had 21.1 GiB free on a 450 GiB ZFS volume.
`just sweep-status` from `fix/schema-cache` showed 32.5 GiB in estimated
savings and 53.6 GiB free after cleanup. Both numbers were consistent with the
scan it ran. The volume row described the entire shared filesystem, while the
estimate covered only the checkout where the command ran and the configured
stale external targets.

Read-only previews and allocated-size measurements on that host showed how
much the estimate depended on the launch directory.

| Checkout on the same volume | Allocated Cargo target size | Estimated reclaim when previewed alone |
| --- | ---: | ---: |
| `feat/fix-sequence` | 264 GiB | 201.7 GiB |
| `fix/schema-cache` | 52 GiB | 32.5 GiB |
| `main` | 4.6 GiB | 0 GiB |

These are independent estimates. The size cap depends on free space after
earlier passes, and shared blocks or snapshots can retain data on disk after
deletion. A combined preview needs to calculate its own aggregate.

The daily systemd service also had an independent failure. Its `ExecStart`
and `WorkingDirectory` named the deleted `fix-biscuit-terminal` worktree.
The journal recorded `203/EXEC` for every scheduled run from November 27
through December 1 because systemd could no longer start the script. The
timer still advertised its next run. Reinstalling the current implementation
from `main` would give the timer a durable path and leave both large linked
targets outside its scan.

## Why the commands behaved this way

- The dispatcher selects a checkout. On Unix, manual execution defaults to
  one Git top-level directory and the preview protocol keeps only its first
  root. Native Windows takes one `RepoRoot` in both entry points. No default
  path enumerates the repository's registered worktrees. The Windows SSH
  preview sends its script from the calling machine, while execution uses the
  destination's copy. They can disagree when the two checkouts are on
  different revisions. [Dispatcher](^scripts/sweep-host.sh) · [Unix policy](^scripts/sweep.sh) · [Windows policy](^scripts/windows-cargo-sweep.ps1)
- In a read-only fixture, a recursive sweep launched from the parent
  checkout found a nested checkout's local `target/`. Launching from the
  nested checkout picked up its configured external target. Discover and
  resolve each selected checkout from its own directory to account for both
  behaviors.
- The scheduler writes paths derived from the checkout that installs it.
  Linux and WSL2 use systemd or cron, macOS uses launchd, and native Windows
  uses Task Scheduler. Each can keep a registration after that checkout is
  removed. Linux status checks the working directory and macOS status checks
  whether launchd loaded the job. A loaded job can still have a missing runner.
  Reinstalling the cron job strips the old management comment but can leave
  its command behind when the checkout path changes.
  [Linux scheduler](^scripts/linux-cargo-sweep.sh) · [macOS scheduler](^scripts/macos-cargo-sweep.sh) · [Windows preview](^scripts/windows-sweep-preview.ps1)
- The Unix stale-target pass searches configured locations, by default
  `~/.cache`, within a bounded depth for Cargo cache markers and applies an
  age cutoff. It cannot substitute for worktree discovery. The host also had
  a 39 GiB Cargo target in a separate checkout at `~/.cache/rb-p7/repo` and
  a 13 GiB target in a separate cross-check clone. Those measurements explain
  additional volume use. They give no basis for automatic deletion.

## Required behavior

### Use the repository's current worktrees

By default, `just sweep`, `just sweep-status`, and the scheduled job select
all existing worktrees registered to the selected repository on that host,
including its primary checkout. Read Git's machine-readable worktree list on
each invocation, using the primary checkout first and Git's order for linked
worktrees. Preserve paths containing spaces and deduplicate aliases by
filesystem identity. Include detached and locked worktrees if present.
Skip bare entries, missing paths, and entries Git marks prunable
because their registration is stale. Confirm that a path still belongs to
the selected repository before processing it. If discovery fails, report
the error and stop before mutation. Report a checkout that disappears or
becomes unreadable after discovery and mark the run or estimate incomplete.

An explicit root passed to the lower-level sweep still restricts the
checkout passes to that root. Keep Unix's explicit list of roots and the
read-only form, and Windows's explicit `-RepoRoot` and `-MaxSizeGB`. The
native Windows build preflight must pass its checkout explicitly so a build
short on space still attempts reclaim only for its own checkout. Run
Cargo against each selected checkout from that checkout's directory so
its configuration resolves the same way regardless of where sweep was
launched. [Windows build preflight](^scripts/storage-preflight.sh)

Keep the existing host selectors and checkout fallback order. An SSH
destination selects a repository on that machine, then discovers worktrees
there. `all` visits the local machine and each distinct configured build
destination, continuing after individual failures and returning failure if
any host fails. Keep the ability to use an older remote fallback checkout
by running matched preview and execution logic from the calling version.
On native Windows this includes the shared policy and discovery logic, even
when SSH uses `cmd.exe` and its shorter command-line limit.

### Keep cleanup within the selected scope

Separate clones stay outside the checkout scan even when they have the same
remote or are nested under a selected worktree. Stop recursive discovery at
each nested checkout boundary and process a registered nested worktree only
when its turn comes. Resolve filesystem aliases before applying scope checks.
Process the same physical target only once, even if several checkouts use
it. Show those checkouts together for that target.

Default manual and scheduled sweeps follow each selected checkout's effective
Cargo target settings, including output outside its worktree. Apply the
platform's artifact cleanup passes to such targets. Preview and execution
list the external path and the selected checkouts known to use it. If the
target resolves inside an unselected checkout, skip it and report why.

For example, the Windows schedule still caps output configured at
`W:\cargo-output`. If two selected worktrees use that directory, apply the
cap once and list both worktrees. An independent clone sharing that external
directory can lose reusable artifacts and may need to rebuild them. The
external path remains protected from whole-directory orphan cleanup.

Run the existing Unix stale-target pass once after all checkout passes. Keep
its configured search locations, depth, Cargo marker, and age cutoff. Exclude
a candidate that is inside a Git checkout or contains one, or that overlaps a
selected checkout or a known configured target in either direction. Protect
`CARGO_TARGET_DIR` even when it is outside a checkout. This protection
includes other registered checkouts even when an explicit root limits the
artifact passes.
If the safety check cannot establish that removing the directory is in
scope, skip it and report the path. Keep the search bounded to the configured
cache locations and their candidates.

### Bind the schedule to a durable checkout

Installing from a linked worktree must anchor both the runner and its working
directory in the repository's primary checkout. Before changing a
registration, verify that the primary checkout has the scripts for the new
sweep behavior. If it is missing or still has older scripts, name the path
and explain how to update it and retry. Quote scheduler paths according to
each scheduler's rules so paths containing spaces survive from install to
execution. Register a repository anchor and discover the roots at run time.

Keep the scheduler, cadence, and uninstall entry point on each platform. Use
the existing job identity. Reinstall must leave one managed schedule, including
when Linux or WSL2 switches between systemd and cron. Remove the managed legacy
cron command together with its marker while preserving other cron jobs. If
the replacement fails, report the failure and whether the previous job is
still registered.

Removing the worktree that installed the job must leave the schedule usable,
and a worktree added later must be included on the next run. Status must
inspect the runner from the actual registration, including a legacy
registration, and check the working directory when one is configured.
Show whether the job is registered, its next run and last result where
available, and which path prevents startup if the runner or directory is
missing. The repair is to update the primary checkout, run
`just install-sweep` on that machine, and check it with `just sweep-status`.

### Report the scope and distinguish estimates from results

Preview and execution must use the same roots, target order, and platform
policy for the same invocation settings. Show the checkout paths, estimated
reclaim by checkout or shared target, and one free-space projection per
filesystem volume. List stale external targets separately from checkout
savings. Count overlapping candidates once across the run. Where allocation
accounting supports hard links, count freed blocks only when the last link
is selected for removal. Retain the existing macOS rule that APFS volumes
sharing container capacity share a projection.

Keep the existing age, incremental, and size thresholds. On Linux, WSL2,
and macOS, finish the incremental, old-toolchain, and age passes for the
checkout before picking its size cap. Pick the cap for each target volume
using the free space there after those passes, including reclaim from
earlier checkouts on that volume. Execution uses a fresh space reading and
keeps the tighter cap when space cannot be read. Preview uses projected
space and identifies an affected projection as incomplete if the volume or
earlier cleanup could not be assessed. On native Windows, keep the existing
size-only policy and label Cargo's artifact sizes as estimates. Status
previews the manual command and shows any different registered schedule
settings so readers can tell which limits the scheduled job uses.

> The Unix cap currently reads free space at the checkout root. Reading it
> at the target volume is an intentional correction. For example, a roomy
> checkout volume should still use the tighter cap for a target on a volume
> with less than 100 GiB free.

The preview performs no cleanup, snapshot thinning, dependency installation,
or schedule changes. Name an unassessed root, target, or pass instead of
showing zero savings for it. Keep the active-build deferral and check again
before each destructive pass or retry. Keep the existing best-effort
snapshot thinning at the end of macOS cleanup. Successful manual and
scheduled runs report the observed free-space change once per affected
volume. This is the before-and-after filesystem reading, which can also
reflect concurrent writes or blocks retained by snapshots. Record scheduled
results in the existing scheduler logs. Record a deferral or failure and
identify any passes already applied. Cleanup failures return a nonzero
exit status. Preserve the existing successful exit for a build deferral.

## Acceptance criteria

- A temporary repository with a primary checkout and two linked worktrees
  produces the same root order, target set, and reclaim estimate from all
  three launch directories. Cover a path with spaces, a locked worktree, a
  stale registration, and a nested independent clone. Record the paths the
  cleanup tool receives to prove explicit single-root and Windows preflight
  calls stay scoped.
- Preview and execution include a configured external target by default,
  list its path and known selected users, and apply the platform's artifact
  passes once when two selected worktrees share it. Both skip and report a
  configured target that resolves inside an unselected checkout.
- Two targets on one volume produce one capacity row and distinct checkout
  estimates. The fixture exercises a crossing of the free-space threshold
  caused by an earlier root. A target on a different volume than its checkout
  uses its own capacity. Overlapping candidates and a shared target are
  handled once, and unreadable input makes the affected estimate incomplete.
- The Unix stale-target fixture reclaims a marked, aged cache directory once.
  It leaves a checkout under the cache search path, its target, and any
  candidate overlapping a protected target untouched.
- A schedule installed from a linked worktree still executes after that
  worktree is removed. The next run picks up a new worktree without a
  reinstall. Status identifies a missing runner even when the working
  directory exists. Reinstall replaces the broken legacy registration.
  Exercise cron migration with a changed checkout path and an unrelated entry.
- Extend [the sweep fixtures](^scripts/test-sweep.py) with temporary
  repositories and controlled scheduler and filesystem responses. Cover
  read-only preview, a build starting between passes, cleanup failure after
  partial success, host-group failure, and SSH dispatch to a fallback checkout
  on an older revision. Run the platform-specific entry points on Linux,
  WSL2, macOS, and native Windows with temporary data and controlled scheduler
  responses.
- On `build-linux`, run one read-only preview from an affected worktree.
  Confirm it lists both targets, gives a projection for their shared volume,
  and reports the registered schedule's real state. If the schedule is
  repaired there, confirm the registered paths point to the primary checkout.
  The recorded disk figures already establish the size of the problem. Use
  temporary data to verify actual cleanup and the before-and-after report.

## Scope boundary

This fix covers Cargo sweep discovery, reporting, and schedule anchoring.
Host-wide disk cleanup, independent clone retention, `/tmp` cleanup,
and Rex or system memory policy are outside this change. Update the
[sweep guide](^docs/kache-strategy.md#run-and-inspect-cargo-sweeps) and
[initialization guide](^docs/initialization.md) when the behavior ships.
