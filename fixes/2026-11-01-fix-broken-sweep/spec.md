---
kind: fix
name: fix-broken-sweep
created: 2026-12-01
status: draft-spec
area: repo
reviewed: false
clarified: false
implemented: false
ready: false
$schema: ^schemas/specification.yaml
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
through December 1. The timer still advertised its next run because the timer
loaded successfully. Reinstalling the current implementation from `main`
would give the timer a durable path and leave both large linked targets
outside its scan.

## Why the commands behaved this way

- The dispatcher selects a checkout. On Unix, manual execution defaults to
  one Git top-level directory and the preview protocol keeps only its first
  root. Native Windows takes one `RepoRoot` in both entry points. No default
  path enumerates the repository's registered worktrees. [Dispatcher](^scripts/sweep-host.sh) · [Unix policy](^scripts/sweep.sh) · [Windows policy](^scripts/windows-cargo-sweep.ps1)
- The scheduler writes paths derived from the checkout that installs it.
  Linux and WSL2 use systemd or cron, macOS uses launchd, and native Windows
  uses Task Scheduler. Each can keep a registration after that checkout is
  removed. Linux status checks the working directory and macOS status checks
  whether launchd loaded the job. A loaded job can still have a missing runner.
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
including its primary checkout. Resolve membership from Git on every
invocation. Use a consistent root order, deduplicate equivalent paths, handle
paths containing spaces, and exclude missing or prunable entries. The same
root selection applies from any linked worktree. An explicit root passed to
the lower-level sweep remains a way to restrict a manual run.

Keep the current host selectors. An SSH destination selects a repository on
that host using the dispatcher, then expands that repository's worktrees there.
`all` still means the local host and configured build hosts. A separate clone,
even one with the same remote, stays outside the default repository scope.
Existing Unix stale-target rules still apply to configured cache locations,
with every selected checkout protected from whole-directory orphan cleanup.

### Bind the schedule to a durable checkout

Installing from a linked worktree must anchor both the runner and its working
directory in the repository's primary checkout. Verify the runner exists
before replacing a registration. If there is no usable primary checkout,
name the missing path or prerequisite in the installation error. Use the
existing job identity so reinstalling replaces a legacy registration. Keep
the existing scheduler, cadence, and uninstall entry point on each platform.

Discover worktrees when the job runs. Removing the worktree that installed
the job must leave the schedule usable, and a worktree added later must be
included on the next run. If the durable checkout or runner is missing,
status must identify the path and show that the job cannot run even if the
timer is loaded. Document the reinstall procedure for existing registrations.

### Report the scope and distinguish estimates from results

The preview and execution must use the same roots, root order, and platform
cleanup policy. Show which checkouts are included and provide an estimated
reclaim breakdown by checkout alongside one free-space projection per volume.
Deduplicate overlapping candidates and hard-linked files where allocation
accounting supports it. Apply free-space-dependent caps using the preceding
passes in execution order, including prior worktrees on the same volume.
Surface incomplete estimates when a root or cleanup pass cannot be assessed.

Keep the existing age, incremental, and size limits. Native Windows retains
its own cleanup policy. Preserve the active-build deferral and check it again
before destructive passes. Successful manual and scheduled runs should show
the measured free-space change by volume. A deferred or failed run must say
so. The preview remains read-only.

## Acceptance criteria

- A fixture with a primary checkout and two linked worktrees produces the
  same root order and reclaim estimate from all three launch directories.
  A separate clone is excluded, and an explicit single-root run is still
  restricted to that root.
- Two targets on one volume produce one capacity row and distinct checkout
  estimates. The fixture exercises a crossing of the free-space threshold
  caused by an earlier root. A target on a second volume gets its own
  projection, and overlapping candidates contribute to the total once.
- A schedule installed from a linked worktree still executes after that
  worktree is removed. The next run picks up a new worktree without a
  reinstall. Reinstall replaces a broken legacy registration, and status
  reports an actionable diagnostic when the registered runner is missing.
- Existing host dispatch, read-only preview, active-build deferral, cleanup
  failure reporting, and protection of unrelated data pass focused tests.
  Extend [the sweep fixtures](^scripts/test-sweep.py) with temporary repositories
  and controlled scheduler and filesystem responses. Verify platform-specific
  entry points on Linux, WSL2, macOS, and native Windows.
- On `build-linux`, a read-only preview from either affected worktree lists
  both targets and explains the volume estimate. The repaired schedule points
  to the primary checkout and resolves the same worktrees. Record actual
  reclaim separately if a live sweep is run.

## Scope boundary

This fix covers Cargo sweep discovery, reporting, and schedule anchoring.
Host-wide disk cleanup, independent clone retention, `/tmp` cleanup,
and Rex or system memory policy are outside this change. Update the
[sweep guide](^docs/kache-strategy.md#run-and-inspect-cargo-sweeps) and
[initialization guide](^docs/initialization.md) when the behavior ships.
