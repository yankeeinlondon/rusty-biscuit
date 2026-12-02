---
kind: plan
total-phases: 5
created: 2026-12-01
status: planned
phase: 6
agent: codex/default
yolo: true
source_files_during_phase_1:
- scripts/sweep_scope.py
- scripts/windows-sweep-scope.ps1
- scripts/test-sweep.py
- scripts/test-sweep-windows.ps1
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/os/macos.md
- .claude/skills/os/windows.md
packages:
- repo-deps
source_files_during_phase_2:
- scripts/sweep-report.py
- scripts/sweep.sh
- scripts/sweep-host.sh
- scripts/ensure-cargo-sweep.sh
- scripts/cargo-path.sh
- scripts/test-sweep.py
- scripts/windows-sweep-policy.ps1
- scripts/windows-cargo-sweep.ps1
- scripts/windows-sweep-preview.ps1
- scripts/test-sweep-windows.ps1
- scripts/storage-preflight.sh
- justfile
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/windows.md
- .claude/skills/os/macos.md
source_files_during_phase_3:
- scripts/sweep-schedule.py
- scripts/linux-cargo-sweep.sh
- scripts/macos-cargo-sweep.sh
- scripts/sweep-report.py
- scripts/sweep-host.sh
- scripts/test-sweep.py
- scripts/windows-sweep-schedule.ps1
- scripts/windows-sweep-remote.ps1
- scripts/windows-cargo-sweep.ps1
- scripts/windows-sweep-policy.ps1
- scripts/windows-sweep-preview.ps1
- scripts/test-sweep-windows.ps1
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/os/windows.md
source_files_during_phase_4:
- scripts/sweep-schedule.py
- scripts/windows-sweep-schedule.ps1
- scripts/test-sweep.py
- scripts/test-sweep-windows.ps1
docs_updated_during_phase_4: []
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/os/macos.md
source_files_during_phase_5: []
docs_updated_during_phase_5:
- docs/kache-strategy.md
- docs/initialization.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/kache/SKILL.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/macos.md
source-code:
- scripts/sweep_scope.py
- scripts/windows-sweep-scope.ps1
- scripts/test-sweep.py
- scripts/test-sweep-windows.ps1
- scripts/sweep-report.py
- scripts/sweep.sh
- scripts/sweep-host.sh
- scripts/ensure-cargo-sweep.sh
- scripts/cargo-path.sh
- scripts/windows-sweep-policy.ps1
- scripts/windows-cargo-sweep.ps1
- scripts/windows-sweep-preview.ps1
- scripts/storage-preflight.sh
- justfile
- scripts/sweep-schedule.py
- scripts/linux-cargo-sweep.sh
- scripts/macos-cargo-sweep.sh
- scripts/windows-sweep-schedule.ps1
- scripts/windows-sweep-remote.ps1
documentation:
- docs/kache-strategy.md
- docs/initialization.md
- .claude/skills/os/macos.md
- .claude/skills/os/windows.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/kache/SKILL.md
- .claude/skills/os/build-hosts.md
completed-phase: 5
implemented: true
---

# Fix Cargo sweep scope and schedule anchoring

## Summary and Definition of Done

Make Cargo sweep discover the selected repository’s live worktrees on each invocation. Resolve effective Cargo outputs from their owning checkouts, process each physical target once, and apply the platform’s existing policy in the same order for preview and cleanup. Install schedules against the primary checkout so they survive removal of the installing worktree and pick up future worktrees at run time.

- `just sweep`, `just sweep-status`, and the registered job agree on default scope. Explicit lower-level roots and Windows build preflight bound artifact cleanup. Independent clones, unsafe paths, and configured outputs remain protected from whole-directory removal.
- Preview names every selected checkout, its targets and shared users, the target or checkout estimates, stale external targets, and one capacity projection per affected volume or shared APFS pool. A missing observation is visible. Successful cleanup reports the observed free-space delta once per affected volume. The log distinguishes completion, build deferral, and failure after partial work.
- Schedule installation checks that the primary checkout can run the new scripts, quotes the registered paths, preserves the platform’s cadence and job identity, and supports replacement and uninstall. Status reads the actual registration and names startup blockers, including a legacy missing runner whose working directory still exists.
- Temporary-data acceptance passes on Linux, WSL2, macOS, and native Windows. One read-only preview on `build-linux` demonstrates the live worktree scope and registered schedule state. The guides describe the behavior that ships. [Functional specification](./spec.md)

## Phase 1 — Resolve checkout and target scope

### Necessary Rules

- **Keep the entry points and use one policy entry per platform.** On Unix, `scripts/sweep.sh` becomes the Bash entry for `scripts/sweep-report.py`, which owns both preview and execution. Use `sweep.sh [ROOT ...]` for execution, `sweep.sh --dry-run [ROOT ...]` for a direct preview, and an internal `--status` mode for preview with schedule inspection. Delete `--preview-input` and the single-root NUL protocol from `sweep.sh`, `sweep-report.py::main`, `sweep-host.sh`, and their fixtures together. On Windows, `windows-cargo-sweep.ps1` owns run, dry-run, install, uninstall, and schedule-only status, and `windows-sweep-preview.ps1` forwards to its dry-run and schedule-report path. Keep `-RepoRoot`, `-MaxSizeGB`, `-CargoPath`, `-CargoSweepPath`, and `-LogPath`. Use Python 3.9-compatible standard-library code on Unix and Windows PowerShell 5.1 with .NET on Windows. The prior Unix preview and launchd installer already use Python 3, the macOS rig reports 3.9.6, and the Windows SSH path already targets `powershell.exe`. No new package or CI cell is required.
- **Use the Git common directory as repository identity.** In `scripts/sweep_scope.py::discover_worktrees` and `scripts/windows-sweep-scope.ps1::Get-SweepWorktrees`, run `git -C <anchor> worktree list --porcelain -z` and parse complete NUL-delimited records from checked stdout. Preserve primary-first Git order and paths verbatim. Use `rev-parse --path-format=absolute --git-common-dir` and `--show-toplevel` to confirm each present worktree independently, without inherited Git directory and index overrides. Compare the common directory and top-level path by filesystem identity. Retain detached and locked entries. Skip bare, missing, and prunable records. Report a reused path proven to belong to another repository and exclude it. A command failure, invalid list, or indeterminate initial membership aborts discovery before cleanup or installation. A previously verified checkout that subsequently vanishes, changes identity, or becomes unreadable makes the run incomplete. The first porcelain record is the primary entry even for a bare repository. Never substitute the first usable linked checkout as the installation anchor. [Git worktree porcelain](https://git-scm.com/docs/git-worktree#_porcelain_format)
- **Keep explicit scope separate from repository identity.** The default lookup starts in the launch directory on Unix. Windows defaults to the checkout containing `windows-cargo-sweep.ps1`; the shipped remote entry takes an internal `-RepositoryAnchor` for the selected remote checkout. Unix explicitly supplied directories take argument order, deduplicate aliases, and bound manifest discovery to those directories. Cargo runs from the Git top level for an explicit root inside a checkout, and from the explicit root for a non-Git directory. A set of explicit roots can span repositories. Enumerate other registered worktrees of each represented repository for Unix orphan protection only. A missing requested directory is a located error, while an omitted root outside Git fails discovery. Windows `-RepoRoot` is one explicit checkout for `run` and `-DryRun`. On `install` it selects the repository whose primary becomes the anchor. The scheduled action uses the anchor and omits `-RepoRoot`. This follows the root-list interface in `sweep.sh`, the existing Windows script parameters, and the spec’s explicit preflight exception.
- **Resolve effective targets through Cargo and keep recursive discovery inside checkout boundaries.** In `sweep_scope.py::collect_targets` and `windows-sweep-scope.ps1::Get-SweepTargets`, resolve the root manifest first with `cargo metadata --offline --locked --no-deps --format-version 1 --manifest-path <absolute manifest>` from the owning checkout’s directory. Then visit additional project directories in sorted relative-path order within the scope, pruning `.git`, nested checkouts, known output directories, and hidden directories as in Cargo’s previous project search. Inspect nested manifests adjacent to a local `target` entry. With no root manifest, inspect in-scope manifests to resolve effective output. Resolve root metadata even before output exists. Cargo’s same-directory configuration supplies a configured target for the whole checkout and a default output at each workspace root. An adjacent `target` without a manifest is not a Cargo artifact scope. Do not probe unrelated fixture manifests that have no local output; the repository contains deliberately invalid `Cargo.toml` files under `darkmatter/lib/tests/fixtures/validate` and other fixture trees. Cache workspace member manifests returned by a successful metadata call so they reuse that result. Neither the Git remote URL nor a repository named `rusty-biscuit` conveys membership. [Cargo sweep’s manifest discovery](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/main.rs) · [Cargo target configuration](https://doc.rust-lang.org/cargo/reference/config.html)
- **Identify and bound physical targets before invoking Cargo.** On Unix, use strict canonical resolution of existing paths and device/inode identity. In the Windows scope module, use `CreateFileW` with directory support, `GetFinalPathNameByHandleW`, and `GetFileInformationByHandleEx(FileIdInfo)` for canonical spelling and volume/file identity, including ReFS. Compare ancestry component by component using resolved paths and existing ancestor identities. Resolve the existing prefix of missing configured paths for protection and show known absent targets as absent. Recursive inventory skips alias directories. Check the resolved destination of a manifest-backed target, including a `target` symlink or junction. Resolve the nearest enclosing Git checkout and report an assessed scope skip for any target inside an unselected checkout, equal to a checkout root, or containing one. Unreadable or indeterminate boundary checks make the target incomplete and leave it in place. Apply the same scope checks to the incremental and Cargo passes. Group targets by physical identity in first-owner order and display all selected users. Losing the recorded owner during a run makes that target incomplete and leaves its order unchanged. A configured path outside the selected roots is eligible after the same checks. This follows the spec’s shared-output example, the existing recursive Cargo policy, and the fact that Cargo’s fingerprint walker descends beneath the target. [Cargo fingerprint walk](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/fingerprint.rs) · [Windows filesystem identity](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information)
- **Validate discovery inputs at their boundary.** For Cargo metadata, use `json.loads` with `object_pairs_hook` on Unix. On Windows PowerShell 5.1 use .NET Framework’s `JsonReaderWriterFactory.CreateJsonReader` and read typed members before conversion to a dictionary. Check the absolute `target_directory`, the `packages` array, and member `manifest_path` values before adding the target or caching manifests. For Unix scheduler JSON reuse duplicate-key detection. For plist dictionaries use `plistlib` with a duplicate-checking dictionary type. Let Cargo read its own config files. The current Windows metadata pipeline directly uses `ConvertFrom-Json` and immediately accesses `.target_directory`, which loses the distinction between incomplete input and a known absent output. [Windows PowerShell JSON reader](https://learn.microsoft.com/en-us/dotnet/api/system.runtime.serialization.json.jsonreaderwriterfactory?view=netframework-4.8)
- **Constrain every tool invocation to a single planned target.** In `sweep-report.py::cargo_candidates` and the new Windows `windows-sweep-policy.ps1::Invoke-SweepCargo`, pass the owning manifest without `--recursive`, set the subprocess-only `CARGO_TARGET_DIR` to its approved absolute target, and set Cargo’s working directory to the recorded checkout. Recheck root and target identity before each destructive pass. Never set the caller’s build target environment. Nonrecursive `cargo-sweep` resolves a supplied manifest through metadata. Its recursive mode ignores checkout ownership. Detect failures through both the exit code and `[ERROR]` and `[WARN] Failed to remove:` diagnostics, since version 0.8.0 can log those and return zero. A missing completion record for a known-present target is incomplete; recognize `nothing` as a valid Cargo result. Disable rustup auto-install and force Cargo offline for discovery and preview children. `sweep-host.sh run` retains Unix tool bootstrapping via the calling version of a shared `scripts/ensure-cargo-sweep.sh`, invoked only after discovery and the active-build check. `justfile::_ensure-cargo-sweep` delegates to the same helper. Direct and scheduled runs require Cargo and cargo-sweep already installed. [Cargo sweep CLI and return paths](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/main.rs) · [Cargo sweep removal diagnostics](https://docs.rs/crate/cargo-sweep/0.8.0/source/src/fingerprint.rs) · [Rustup auto-install](https://rust-lang.github.io/rustup/environment-variables.html)
- **Apply the Unix caps per target volume after the early passes for that checkout.** Preserve the incremental cap of 15 GiB for `incremental` and `incremental.kache-auto` combined, then `--installed`, then `--time` with a 14-day default. Finish these passes on all targets assigned to an owner before its size-cap passes. Use 200 GB at or above 100 GiB free and 120 GB below it, preserving the `SWEEP_*` overrides reflected in `sweep.sh`. Execution reads fresh target-volume capacity just before its cap. Preview uses the run’s initial capacity plus prior estimated reclaim on that pool, including earlier checkouts. Unknown free space or an unassessed earlier pass on that pool uses the pressure cap and marks that pool incomplete. A failure to locate the volume of unassessed cleanup makes every potentially affected projection incomplete. Windows applies only `--maxsize`, defaults to 80 GB, and preserves the 1–1000 GB parameter range. `scripts/storage-preflight.sh` passes the native absolute Git top level explicitly as `-RepoRoot`, preserving its requested cap and headroom recheck.
- **Use one allocation ledger for the Unix preview.** Extend `sweep-report.py::Allocation` from one checkout to one run. Use unique selected directory entries across targets and earlier passes, track inodes separately for hard links, and credit allocated blocks only when all links are selected. Retain `st_blocks * 512`, `statvfs`, and the APFS `(container, capacity)` pool key. For a cap preview, use Cargo’s `size_to_remove` and its dry-run candidates, subtract unique earlier logical bytes under the target, and estimate only the residual share of newly selected single-link candidates as `min(remaining overage, new logical bytes) / new logical bytes`. Credit hard-linked allocations in that batch only when the batch is fully selected and all links are accounted for. A proportionally estimated batch leaves its entries in a separate deduplication ledger and does not advance confirmed link counts. Mark proportional cap rows as estimates. This extends the current `preview::record` calculation while avoiding hard-link credit from paths whose removal is only estimated. Native Windows uses Cargo’s per-target logical estimates and one capacity row per volume identity, using `GetVolumePathNameW` and `GetDiskFreeSpaceExW` on the resolved target. Aggregate each pool’s reclaim at most to its used capacity. Both platforms name the target and pass that produced an incomplete estimate.
- **Keep orphan discovery bounded and conservative.** On Unix, use one stale-target pass after checkout passes. Preserve `SWEEP_ORPHAN_DAYS` defaulting to the age limit, colon-separated `SWEEP_ORPHAN_DIRS` defaulting to `${XDG_CACHE_HOME:-$HOME/.cache}`, `CACHEDIR.TAG` at depth 2–3, Cargo marker text, and the candidate freshness scan at depth 0–3. Ignore empty path-list segments. Resolve relative search locations against the primary checkout for default runs and the first explicit root for explicit runs. Guard both directions of overlap with selected and registered checkouts and effective configured targets, including `CARGO_TARGET_DIR` resolved from each relevant checkout. Check ancestors for a Git boundary and check the candidate tree for contained Git checkouts. Inspect only configured locations and candidates, without walking unrelated host directories. A candidate with ambiguous identity, unresolved protection, or unreadable safety checks stays in place and is named. Sort eligible parents before descendants and deduplicate aliased search locations and physical candidates. Recheck a candidate before deletion or retry. This supersedes `sweep.sh`’s assumption that any stale Cargo-tagged external directory is an orphan.
- **Keep the pass log and exit state authoritative.** Run the active-build guard before cleanup and again before each destructive operation and retry. Preserve the Unix process names, Windows process names, optional macOS thinning at the end, and Unix’s one retry for a directory-not-empty race only. A build deferral on an otherwise complete run exits zero and lists already-applied passes. An actual cleanup error exits nonzero and stops further mutations on that host. Name the failed pass as potentially partial. A late missing or unreadable checkout makes the run nonzero. Continue independently verified scopes and suppress uncertain whole-directory removals. Take a baseline for each volume before the first mutation affecting it, then read once after the final platform action and report the observed delta, including zero. A failed baseline or final reading leaves the run incomplete and names the volume. A failed intermediate reading still permits the tighter cap. Track completed passes under their checkout and target. Preview runs no destructive action or tool install, even when a build is active. An incomplete preview prints its remaining verified estimates and exits nonzero. An absent or broken schedule alone is reported as schedule health and does not fail an otherwise complete manual preview. The current `defer_if_building`, `remove_tree`, and Windows `Tee-Object` block establish the behavior to preserve and extend.
- **Register a durable runner, with the current job identities.** Use `sweep-schedule.py` for Unix installation, uninstallation, and inspection. Keep `linux-cargo-sweep.sh` and `macos-cargo-sweep.sh` as scheduled runners. Use `windows-sweep-schedule.ps1` from `windows-cargo-sweep.ps1` on Windows. Before a scheduler write, discover the primary and require the literal `# sweep-schedule-contract: 1` marker in its platform runner and the readable runtime files it loads. The Unix set is its runner, `sweep.sh`, `sweep-report.py`, `sweep_scope.py`, and `cargo-path.sh`. The Windows set is `windows-cargo-sweep.ps1` and the `windows-sweep-{scope,policy,schedule}.ps1` modules. A missing, bare, or older primary produces its path and instructions to update it and rerun `just install-sweep`. Register the primary working directory and runner with no explicit root list. Preserve systemd’s daily 04:00 persistent timer with 30-minute randomized delay, cron’s daily 04:00 fallback, launchd’s Sunday/Wednesday 04:00 job, and Task Scheduler’s current-user daily 04:00 task with its existing principal and execution settings.
- **Keep scheduler settings visible from the registrations.** Put normalized values for the seven Unix `SWEEP_*` policy knobs and any explicitly set `SWEEP_LOG` into each managed Unix registration. Apply them through systemd `Environment=`, the cron command’s `env` arguments, or launchd `EnvironmentVariables`. Preserve Cargo’s effective runtime configuration; show registered Cargo environment overrides when the scheduler exposes them. Keep Windows’s registered `-MaxSizeGB`, executable paths, and `-LogPath`; parse the real action arguments. Status compares the scheduled values and explicit legacy roots with the manual invocation and labels unresolved inherited settings as unknown. This avoids presenting a configured task cap or the legacy checkout restriction as the manual estimate. `sweep-host.sh::sweep_schedule` and `windows-sweep-preview.ps1` currently display schedule state without the actual policy inputs.
- **Give each scheduler its own path encoding and migration.** For systemd, render `WorkingDirectory=` as the literal absolute value with `%` doubled and internal spaces preserved, and render `ExecStart=:/bin/bash "<script>" run` using systemd argument escapes and doubled `%`. Reject unrepresentable control characters before registration. For cron, shell-quote the working directory, environment values, and script and escape `%` at the cron layer. Recognize marker-paired managed commands and the exact markerless signature from the old generator, `0 4 * * * <root>/scripts/linux-cargo-sweep.sh run <same-root>`. Preserve other crontab lines byte-for-byte. For launchd, use `plistlib` and an argument array. For Windows, use Windows argv quoting in `New-ScheduledTaskAction` and read it with `CommandLineToArgvW`. Use one registration per platform, snapshot the prior managed state before replacements, and restore it after a failed write or activation. Report the actual surviving registration after rollback. Linux falls back to cron when no usable user systemd manager exists. An existing user-manager endpoint that cannot confirm deactivation makes the migration fail with its previous registration intact. This follows the existing named migrations and systemd’s distinct `WorkingDirectory` and `ExecStart` parsers. [systemd parser](https://github.com/systemd/systemd/blob/v257/src/core/load-fragment.c) · [Windows argument parsing](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-commandlinetoargvw)
- **Inspect the registered runner, directory, and latest available outcome.** Read effective Linux service argv with `busctl --user --json=short get-property` for `ExecStart`, and read `WorkingDirectory` via `systemctl show`. Read loaded state, last trigger and next timer time, and the manager’s result. Use the last matching `journalctl --user -u ... -o json` outcome when the manager has no exit timestamp or invocation result. For installed but unloaded managed units, inspect their on-disk registration. Read the managed cron command without evaluating it and use the existing log for the last result when available. For macOS prefer the loaded job in `gui/<uid>` or `user/<uid>` as shown by `launchctl print` and use its arguments, directory, and exit state. Fall back to the registered plist for an unloaded job and report the calendar when no next run timestamp is exposed. On Windows inspect `Actions.Execute`, the actual `-File` argument, the action working directory, and `Get-ScheduledTaskInfo`. Check runner and working directory independently. A pre-plan check on `build-linux` found a loaded timer and a deleted legacy runner. The live manager reported `Result=success` without a process exit timestamp, and the journal recorded `203/EXEC`. `Result` alone is insufficient.
- **Ship the caller’s code over SSH for both operations.** Keep the fallback order from `sweep-host.sh`, starting with the destination’s standard coding checkout, then the registered task’s checkout on native Windows, then the calling worktree’s cross-check clone. Build the fallback suffix with `cross-check-hosts.sh::calling_host_identity`. Use the destination paths as repository anchors. Both operations stage the calling version in a unique remote temporary directory, run it from the selected destination checkout, propagate the exit code, and clean up the staging directory. Stream a fixed Unix file list as tar through `ssh -T` to a small `bash -lc` loader. On Windows send a Base64-encoded UTF-8 JSON bundle of named file bytes and invocation settings on stdin to a short fixed UTF-16LE `-EncodedCommand` loader. The loader reads `[Console]::In.ReadToEnd()`, writes only the known bundle files, and calls the staged `-File` entry point. A read-only SSH probe confirmed that transport on the Windows PowerShell 5.1 rig. Use the same Windows loader for PowerShell and `cmd.exe` SSH shells and assert that its remote command stays below 8,191 characters. Run the Unix entry points with `python3 -B` to avoid bytecode writes to the source tree. Preserve `all` order, exact-destination deduplication, and continuation with aggregate failure. The existing Windows preview-only payload and old-revision run invocation are replaced together. [Windows command-line limit](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/command-line-string-limitation)
- **Keep measurement and rollout within the fix.** No performance spike is needed. The spec’s read-only 264 GiB, 52 GiB, and 4.6 GiB target observations establish why one checkout’s preview undercounts the volume. Run a single live `just sweep-status` in this worktree on `build-linux` after implementation. Keep the current machine’s live registration and targets untouched in this change. The primary checkout is a different revision and lacks the new contract. Prove repair and real removal with temporary data instead. Report the observed live registration and provide the repair command in the guide. Copy code to remote test scratch directories without moving or updating standing checkouts.

### Wave 1

- [x] **Unix scope**
  - Add `scripts/sweep_scope.py` with checkout identity and origin records, `discover_worktrees`, `collect_targets`, and a shared primary-anchor check. Return ordered selected roots, protected registered roots, unique targets with owning manifest and users, and located assessment errors. Use the same target record in both execution and preview.
  - Preserve directory identity across aliases, classify missing entries separately from access errors, and stop nested discovery at independent clones and registered nested worktrees. Validate `target_directory` as a nonempty absolute path from Cargo. Record the identity used to revalidate target and checkout before execution.
- [x] **Windows scope**
  - Add `scripts/windows-sweep-scope.ps1` with `Get-SweepWorktrees`, `Get-SweepTargets`, the matching primary-anchor check, and the Win32 path and volume helpers. Use `System.Diagnostics.Process` with an explicit working directory and concurrent stdout/stderr reads for Git and Cargo. Preserve NUL bytes in Git stdout and handle spaces and UTF-8 without PowerShell’s line splitting.
  - Match the Unix record semantics and target ordering. Keep invocation and platform helpers independently callable by the Windows fixture; use Windows PowerShell 5.1 syntax throughout.

### Checkpoint

- A temporary repository discovered from each of its live worktrees gives the same physical root order. An explicit root changes only selected artifact scope. Reusing, deleting, or denying access to a path has a reproducible diagnostic and outcome at the scope boundary.

## Phase 2 — Apply and report the cleanup policy

### Wave 2

- [x] **Unix policy**
  - Consolidate `sweep.sh` and `sweep-report.py` into one policy entry. Keep the Bash launcher, move settings, per-root pass ordering, bounded stale-target scanning, and result logging into the Python engine, and remove the old preview protocol. Render with the existing plain, bold, and color behavior. Retain the pre-cleanup top-ten census on execution using the scoped targets.
  - Reuse `Allocation`, `apfs_container`, the Cargo candidate parser, and formatting where they fit the new data. Validate Cargo’s logged target and candidate paths against the approved target. Preserve physical counts across earlier roots, passes, and candidate overlaps. Show grouped target users, status for known missing and unassessed targets, separate orphan savings, and volume capacity and projected or observed change.
  - Implement the safe stale-target pass and active-process guards, including the retry and macOS snapshot thinning. Preserve exit status through reporting. Extract the existing cargo-sweep installation recipe into `scripts/ensure-cargo-sweep.sh` and route `justfile::_ensure-cargo-sweep` to it.
- [x] **Windows policy**
  - Add `scripts/windows-sweep-policy.ps1` and route both public PowerShell scripts through it. Keep the preview formats, diagnostics, and registered log location. A dry run reports the manual invocation only and omits logfile creation and writes. A run captures Cargo’s status and diagnostics before reporting success.
  - Default to one 80 GB cap for each planned target. Aggregate Cargo’s reported artifact sizes by volume and include the selected roots/users next to each target estimate. Measure capacity before and after across actual target volumes. Preserve the explicit Cargo, cargo-sweep and log path parameters, and use matching path resolution for preview and execution.
- [x] **Preflight wiring**
  - In `scripts/storage-preflight.sh`, capture `git rev-parse --show-toplevel` at the original build launch directory and convert it with `cygpath -aw` alongside the runner path. Pass `-RepoRoot` and the existing `-MaxSizeGB`. Preserve the current behavior off native Windows and the second headroom measurement.

### Checkpoint

- Exercise both modes over a controlled two-root dataset. Confirm the actual Cargo argument vectors, shared-target deduplication, target-volume cap transition, complete and incomplete capacity rows, and a real temporary file removed during execution only. Use an injected successful-but-error-logging Cargo result to prove that partial failure returns nonzero.

## Phase 3 — Anchor schedules and ship matched remote invocations

### Wave 3

- [x] **Unix schedules**
  - Implement `scripts/sweep-schedule.py` with `install`, `uninstall`, and `status` subcommands. Use it from the Unix wrappers and `sweep-report.py --status`. Keep scheduler-specific rendering and inspection with this entry; the wrappers run the anchored policy with no frozen roots. Preserve Linux’s `run [ROOT ...]` override and its log path, rotation, and last-run tail. Preserve launchd’s stdout and stderr log paths. The Unix anchor version marker lives in each scheduled wrapper.
  - For Linux and WSL2 preserve the local data-directory unit files and `timers.target.wants` link, with the optional noninteractive linger handling. Snapshot both the unit files/link and crontab before changing them. Stop the old provider and stage its removal before activating the replacement. Restore prior files, crontab, and live timer state on failure. Uninstall removes managed persisted registrations from both providers and stops any loaded managed timer. Report each provider on status when a legacy duplicate exists. Preserve unrelated cron entries and use the exact ownership rules above.
  - For macOS stage and lint the plist before booting out the old job. Replace the on-disk plist atomically, bootstrap in the GUI domain when present and user domain otherwise, and restore the prior plist and loaded state on failure. Uninstall checks both domains for the managed label. On Linux and macOS, verify and report the actual runner and directory and preserve read-only status inspection.
- [x] **Windows schedule**
  - Move install, uninstall, and schedule-only inspection into `scripts/windows-sweep-schedule.ps1`; dot-source it from `windows-cargo-sweep.ps1` with the contract marker on the latter. Validate the primary before invoking scheduler commands. Register the same task name, cadence, principal, and task settings with a quoted runner, primary working directory and anchor, and persisted cap and tool/log paths.
  - Save the previous task definition before force replacement and restore it when registration fails and the old action no longer survives. Read back actual task state and action for success, rollback, and status. Expose the actual runner, working directory, next run, and last result even for an older action with `-RepoRoot`. Use the registered log path for scheduled results.
- [x] **Remote dispatch**
  - Update `scripts/sweep-host.sh` to delegate to the matched local entry points and ship the current runtime files for both SSH modes. The Unix tar includes `sweep.sh`, `sweep-report.py`, `sweep_scope.py`, `sweep-schedule.py`, `cargo-path.sh`, and `ensure-cargo-sweep.sh`. The Windows stream includes both PowerShell entry points and all three PowerShell helper modules. Keep the SSH OS probe, selectors, spinner, rendering switch, and exit propagation. Use `BatchMode=yes`, disable PTY allocation, and preserve the checkout fallback probes for the existing entry files on destination checkouts.
  - Leave fallback repo contents intact. Quote the remote selection inputs, preserve `CODING_DIR` with spaces, exercise both Windows login shells, and prove that a fallback checkout which lacks all new helpers still previews and runs with the same shipped policy. Limit temporary payload files to the managed scratch directory and remove it on success or failure.

### Checkpoint

- Install from a linked worktree using fake schedulers. Invoke the registered action from its registered working directory after removing that worktree, then add another worktree and invoke it again. The active registration stays at the primary checkout and the next invocation includes the added worktree. Run a broken legacy status case, cron migration in both directions, replacement failure with rollback, and SSH fallback parity before expanding the acceptance fixtures.

## Phase 4 — Verify inputs, safety, and platform behavior

### Input robustness

Read Cargo’s metadata output through the platform JSON loader and validate the internal records consumed for discovery. Validate the Git worktree stream and recognized scheduler response shapes at their readers. The default invalid-input outcome is a located diagnostic and an incomplete result. No sweep action runs for invalid root discovery, no cleanup runs for a rejected manifest or target, and no new scheduler registration is published from invalid installation input. Status may still display verified observations. Missing scheduler registration is a valid “Not installed” result. A missing optional last/next runtime observation is an unavailable field. A valid but empty scope or no live target emits the verified empty result. An absent settings variable uses the documented default. A supplied empty legacy optional settings variable follows the prior `${VAR:-default}` shell behavior. An absent optional legacy property is shown as unknown when the actual runtime value cannot be established. Explicit null in a required value is invalid.

- For Cargo JSON, test `target_directory` as a required nonempty absolute string. Test absent, null, wrong type, empty and non-absolute values through the resulting public scope and preview. For the `packages` array test absence, null, non-array, one invalid element, all invalid elements, and a valid empty array. Require each consumed `manifest_path` to be an absolute, nonempty string. Use a genuine successful `cargo metadata` result as the control and derive the empty-array and invalid variants by editing that result. Both readers reject duplicate load-bearing keys, malformed documents, and trailing content.
- For Git porcelain test an unterminated stream and missing, empty, or duplicate `worktree` fields at the public entry point. NUL delimiters permit a path with spaces or a newline; retain a positive fixture and cover a locked reason containing whitespace. Ignore unknown non-ownership attributes for Git compatibility and reject invalid record boundaries.
- For scheduler readers use real-tool response fixtures. Systemd `ExecStart` D-Bus JSON carries its type and entry array, with executable and argv fields validated before inspecting the runner. The same required-string and required-array shape cases apply to launchd plist `ProgramArguments` and Windows Task Scheduler’s actions and runner arguments. A registration with malformed or unavailable required fields reads as registered with unknown startup state and a located diagnostic. The legacy cron reader accepts known managed forms and leaves unknown lines in place. Reject duplicate load-bearing plist or JSON keys and trailing data where that loader permits it by default. A valid but empty action list produces a registered job with a missing runner, distinct from no registration.
- Exercise the shared field validators in process through the scope and schedule inspection results. Use a control, a malformed input, and a missing required value through each CLI parser boundary. Assert the location, surviving registration state, and absence of cleanup calls. Do not spawn a process for every field shape. Search the new input code for default-on-error, null/absent conflation, and filtering invalid elements into an empty collection.

### Wave 4

- [x] **Unix fixtures**
  - Extend `scripts/test-sweep.py` using temporary Git repositories with fixture-only identity, primary and two linked worktrees, a locked detached worktree with spaces, a missing/prunable registration, and a nested independent clone. Add a registered nested worktree case, a symlink alias, shared external and cross-volume output cases, and a configured target reached through an alias into an unselected checkout. Record worktree order, target users, Cargo cwd and arguments, and byte estimates. Assert identical scope and estimates from the three launch directories and a single aggregate for a direct multi-root preview.
  - Add a per-volume threshold crossing from an earlier owner, APFS shared-capacity and distinct-capacity cases, an overlapping candidate and a multiply linked file spanning passes/targets, and completeness tests for permission denial and a checkout removed after discovery. Verify an orphan removed once, a fresh candidate left intact, and both overlap directions against registered/configured protection, including with explicit scopes. Exercise orphan markers above and below the depth boundary, a checkout above and below a candidate, and uncertainty in the safety scan. Assert a build starting between passes or before retry defers successfully and that a tool failure after a completed pass exits nonzero with a partial-run log.
  - Use controlled scheduler tools to verify systemd and cron migration, an unrelated cron row, unit paths with spaces and `%`, an older or incomplete primary, start failure and restoration, and a legacy missing runner with an existing working directory. Exercise launchd action and plist round-trips, stored settings versus the manual environment, and read-only live inspection. Check `all` and Unix remote fallback through the dispatched command with a stub SSH transport.
  - Own the suite dispatcher in `test-sweep.py`. On Windows invoke `powershell.exe -NoProfile -NonInteractive -File scripts/test-sweep-windows.ps1` and propagate its exit status.
- [x] **Windows fixtures**
  - Add `scripts/test-sweep-windows.ps1` with a thin in-process harness for Task Scheduler cmdlets, volume responses, and process checks. Use real Git for temporary worktrees, a directory junction to prove physical aliasing, and a temporary Cargo workspace. Record executable, working directory, manifest, configured target, and cap for each fake cargo-sweep invocation.
  - Cover matching preview/run scope, an external configured shared target, an unselected checkout boundary, missing or unreadable scope, real temporary removal with a controlled reported volume delta, and manual cap versus registered cap. Exercise explicit `-RepoRoot` and the `storage-preflight.sh` `-RepoRoot` argument from Windows Bash, using low-space/recovered-space responses and recorded native arguments. Run a fake scheduled action after linked-worktree removal and addition, verify legacy runner inspection and failed replacement state, and exercise both Windows SSH loaders with a stub destination on an older checkout. Reject any write during preview other than transient fixture/transport staging.

### Checkpoint

- Run `python3 -B scripts/test-sweep.py` locally and `bash -n` separately for `scripts/sweep.sh`, `scripts/sweep-host.sh`, `scripts/linux-cargo-sweep.sh`, `scripts/macos-cargo-sweep.sh`, `scripts/ensure-cargo-sweep.sh`, and `scripts/storage-preflight.sh`. On native Windows, parse the PowerShell scripts with the 5.1 AST parser and execute the fixture through `py -3 -B scripts/test-sweep.py`. A passing fixture names the platform adapter that ran. Preserve the existing test cases for render modes, units, active-build retry, and dispatch continuation while replacing assertions that hid checkout paths.

## Phase 5 — Document and verify the four environments

### Wave 5

- [x] **Update guides**
  - Update `docs/kache-strategy.md` and `docs/initialization.md`. Replace single-checkout and orphan-by-construction claims with examples of multiple worktrees, explicit scope, external/shared targets, per-volume cap selection, and estimated versus observed free space. Document the established host fallback order and the actual schedule state and policy settings shown by status.
  - Explain the repair sequence with `just install-sweep` after updating the primary checkout, then `just sweep-status` on that machine. Document scheduler cadence, logs, and the primary-checkout contract. Update the sweep summaries in `.claude/skills/rust-devops/SKILL.md`, `.claude/skills/kache/SKILL.md`, and `.claude/skills/os/build-hosts.md`. Preserve historical measurements and clarify that a separate standing clone is outside the scheduled checkout scan.
- [x] **Exercise platforms**
  - Run the Unix fixture on local native Linux and the configured `BUILD_WSL` and `BUILD_MACOS` hosts. Run the native fixture on `BUILD_WIN`. Use `ssh -T -o BatchMode=yes -o ConnectTimeout=15`, stage only the test and script files in remote temporary directories, and use `bash -lc` for WSL so it has its normal Cargo path. On macOS run the suite with the host’s Python 3 and Bash. On Windows use the native `py -3` launcher and PowerShell `-NoProfile -NonInteractive`. Remove test scratch directories. All operations use controlled scheduler responses and temporary output paths. Record the exact command, host environment, test count, and result for each leg. A disconnected configured host gets one reconnect and a recorded verification failure when the reconnect fails. Resume the remaining evidence work independently.
  - Prove the Rust tool boundary on Linux with the installed cargo-sweep and a dependency-free temporary Git workspace. Use `cargo generate-lockfile --offline` and `CARGO_INCREMENTAL=1 cargo build --offline --locked` in that workspace. Set `SWEEP_INCREMENTAL_MAX_GIB=0` and use a fixture-only cache search directory. Run `sweep.sh --dry-run <fixture-root>` followed by `sweep.sh <fixture-root>`. Verify that preview leaves the populated incremental directory in place, cleanup removes it, the Cargo passes ran on that target, and the result contains the observed volume delta. The pre-plan trace found cargo-sweep 0.8.0 on native Linux and verified its metadata path against this checkout.

### Final acceptance

- [x] **Inspect live status**
  - Run `just sweep-status` once from `/home/build/wt/rusty-biscuit/feat-fix-sequence` on `build-linux` after the fixture checks. Confirm `feat-fix-sequence` and `fix/schema-cache` appear in discovery order after the primary, their targets are identified, and they share a single projection. Compare the schedule section to read-only `systemctl --user show` and the last unit journal result. Record the actual displayed state and any incomplete input by path. Take this evidence without running cleanup, installing dependencies, refreshing the launch registration, or repeating size surveys.
- [x] **Audit completion**
  - Check each acceptance criterion in `./spec.md` against the fixture names and live evidence. Confirm shell and PowerShell quoting round-trips, log and exit results on every entry, the set of shipped SSH files, and `git diff --check`. Confirm documentation matches the observed behavior and update behavior comments with their code. Record remaining verification failures and the live operational state for the review after Phase 5.