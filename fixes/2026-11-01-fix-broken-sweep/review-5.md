---
$schema: feature-review.yaml
ready: false
findings:
    - id: R5-F1
      priority: medium
      description: Schedule verification overlooks additional commands
    - id: R5-F2
      priority: high
      description: Linux schedule status can report the wrong log
    - id: R5-F3
      priority: medium
      description: Preview compares every candidate with every earlier candidate
    - id: R5-F4
      priority: high
      description: A log that stops accepting writes can prevent scheduled cleanup
    - id: R5-F5
      priority: medium
      description: An unassessed earlier target can leave a later preview using the roomy cap
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.2-sol
recurrence: true
created: "2026-12-02T06:57:26+00:00"
spec: 2026-11-01-fix-broken-sweep/spec.md
implemented: false
description: "A **fix** review of `2026-11-01-fix-broken-sweep/spec.md`"
fix: 2026-11-01-fix-broken-sweep/review-5.md
previous: 2026-11-01-fix-broken-sweep/review-4.md
---

# Review 5 · Fix broken Cargo sweep

**Production readiness is false.** The prior repair passes its original reproductions. Five findings remain from new reproductions. A status command can attribute an unrelated log to the installed schedule, and a scheduled sweep can stop before cleanup if an opened log rejects writes. Other findings cover extra scheduler commands, preview time on large candidate lists, and cap selection after an earlier target becomes unassessed. Each repair fits the current specification.

## Previous Finding Verification

The required instances below come from the review 4 repair ledger. I checked the shipped fixtures on Linux and native Windows, reran the Unix suite on WSL2 and selected cases on macOS, and traced the clean controls through their production callers. The earlier reviews had no human rulings and left only the carried scheduler finding open going into review 4. [Review 4 finding ledger](./review-4.md#finding-ledger)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R2-F2 — An unreadable scheduler can leave a live job after a reported uninstall | R2-F2.1–R2-F2.12 | **verified fixed** | The Unix fixtures distinguish denied cron and systemd reads from absence, preserve the provider state, and name surviving jobs during uninstall and migration. The launchd fixtures refuse a source with an edited cap before unloading, check both domains, and name a cap changed during restoration. Linux rollback finds a changed cap or missing cron entry after read-back. The native fixture catches a changed first action after XML restoration and reports a denied read-back as unknown. The no-prior-task and independent uninstall controls passed. | R5-F1 covers the additional-command sibling. The earlier cases changed the displayed command or its settings. |
| R4-F1 — Overlapping targets overstate preview savings | R4-F1.1–R4-F1.7 | **verified fixed** | On Windows the nested fixture credits 24 KiB once, sends verbose requests only for nested previews, and observes a single volume delta after actual removal of the temporary artifacts. The 16 KiB and 12 KiB cap fixture now totals 16 KiB in either order on both implementations. The shared-target, per-volume, explicit Windows preflight, Unix hard-link and stale-overlap controls passed. Execution still measures free space directly. | R5-F3 measures the cost of the new candidate accounting and its Unix sibling. |
| R4-F2 — Cleanup resets the apparent age of deeply nested artifacts | R4-F2.1–R4-F2.6 | **verified fixed** | A real Cargo build below a three-level nested target kept its fingerprint access time and the next 14-day age result on Linux, WSL2, and macOS. The shared walk reaches both ordinary and cross-compiled profiles, skips directory symlinks in the profile search, and the restoration-refusal fixture withholds the affected cap. The platform consumers and stale depth limits remain as specified. | None. |
| R4-F3 — An unreadable history log can fail status | R4-F3.1–R4-F3.10 | **verified fixed** | The exclusive Windows file handle leaves both status modes complete with the Task Scheduler result and a located history error. Linux's mode-000 log, the Unix directory-log parser cases, and the journal failure preserve available results. The Linux directory and Windows locked-file runner tests still reach the cleanup engine and return nonzero when the initial append check fails. macOS uses scheduler-owned output. | R5-F4 covers writes refused after a successful open and the native directory-log read. R5-F2 covers selecting a different source file. |
| R4-F4 — Scheduler status drops malformed action data | R4-F4.1–R4-F4.6 | **verified fixed** | Native cases distinguish absent, null and empty action collections and locate malformed entries after a valid one. The systemd fixtures validate every command entry and reject malformed read-back without losing the registration. The unloaded unit fixture passes for repeated and reset directives. The plist and cron controls preserve their single-command semantics. The Windows repeated named-argument case reports the repeat. | The new extra entries in R5-F1 are valid commands. |
| R4-F5 — Installation can report success with a different registered cleanup cap | R4-F5.1–R4-F5.8 | **verified fixed** | The Unix install fixture changes only the cap or age and exercises systemd, cron and launchd with and without a previous schedule. Native fixtures change the cap, operation or log path of the first action and verify compensation. The real temporary Windows task round trip and manual-cap comparison passed. Unix policy comparisons cover the written knobs and explicit `SWEEP_LOG`, and launchd status reads its actual stdout path. | R5-F1 covers a second valid command after the correctly installed first one. |

The repair ledger also recorded R4-X1, a slow Windows rollback fixture found during repair. The split rollback and read-back cases took 1.91 s and 1.84 s in the native run. The slowest shipped native case took 3.07 s.

## Unblocked Findings

### R5-F1 (medium) — Schedule verification overlooks additional commands

**Spec authority.** “Reinstall must leave one managed schedule” and “If the replacement fails, report the failure and whether the previous job is still registered.” The scheduler plan requires checking the installed invocation and accounting for the recovered state. Both systemd oneshot services and Windows scheduled tasks can execute a series of commands. A local systemd drop-in can add an `ExecStart` to the generated service and survive reinstall. A Windows task definition can likewise contain two sweep actions. The verification compares the displayed first command as if it were the complete invocation. [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout) · [Scheduler plan](./plan.md#phase-3-anchor-schedules-and-ship-matched-remote-invocations) · [systemd service manual](https://www.freedesktop.org/software/systemd/man/262/systemd.service.html) · [Microsoft Task Scheduler actions](https://learn.microsoft.com/en-us/windows/win32/taskschd/task-actions)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R5-F1.1 | Loaded systemd command reader and install verification | Appended a valid `/bin/false` entry to the real-format D-Bus response after the newly written sweep command. | Install exited 0 and status printed the sweep command alone. | Check that the installed ordered command list matches the one written. An additional command must reach the existing failed-install path. |
| R5-F1.2 | systemd rollback snapshot and comparison | Started with a one-command timer. The install failed on an altered cap. The rollback response preserved the prior cap and first command and added a valid second command. | The failure named the altered replacement cap and listed the restored timer with no rollback difference. | Report the changed command list after restoration. Keep status available. |
| R5-F1.3 | Unloaded systemd unit file and status | Two `ExecStart=` directives, with a separate reset control. | The parser returned only the first command. The reset correctly discarded everything preceding it. This file projection serves unloaded status. | Preserve reset semantics and the displayed primary runner. Keep the effective list available wherever command equality is decided. |
| R5-F1.4 | Windows action reader and install verification | Appended a valid action requesting an 8 GB sweep after the expected 80 GB sweep action. | `Install-SweepSchedule` printed success and the native probe counted two registered actions. | Reject a changed ordered action list during read-back and follow the existing recovery path. |
| R5-F1.5 | Windows survivor check and XML restoration read-back | Preserved the first action and appended the 8 GB action while failing replacement. Also tested removing the prior task, then restoring it with that extra action. | In the first case no restore occurred. In the second the installer reported “The previous definition was restored.” Both cases left two actions. | Compare all actions when deciding whether to restore and when reporting the result. Keep the original scheduler error. |
| R5-F1.6 | Cron and launchd install, restore and status controls | Reused the one-command fixture. Cron also exercised a second managed row, and launchd exercised a second loaded domain. | Cron identifies individual managed rows and verifies the post-install count. Launchd has one program and argument vector per registration, and separately verifies each previously loaded domain. | Preserve those boundaries. |

Retain the ordered scheduler command or action list for comparison. Check the one command the installer generated during install, and compare rollback with the saved list. Existing status readers can still display the primary runner of a valid multi-command job. This change needs no new configuration or restriction on valid commands. [Systemd command reader](^scripts/sweep-schedule.py#L428) · [Systemd installation and rollback](^scripts/sweep-schedule.py#L1013) · [Windows action state](^scripts/windows-sweep-schedule.ps1#L137) · [Windows comparison and rollback](^scripts/windows-sweep-schedule.ps1#L326)

### R5-F2 (high) — Linux schedule status can report the wrong log

**Spec authority.** Status must show the actual registration and its “last result where available.” Status previews the manual invocation and shows the differences in the registered schedule. Linux log selection treats an override in the shell running status as a property of the job being inspected. Running status from a shell recently used to direct a diagnostic sweep to another log is enough to report the wrong outcome. [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R5-F2.1 | Cron history and status headline | Installed the default cron fixture. Its default log said deferred. Set `SWEEP_LOG` only on the status call to a second log with a newer complete run. | The default call reported deferral. With the shell override it reported “Last result: complete” and cleared the deferral warning. | Read the installed job's log. Preserve the deferral and its warning until that log records a different outcome. |
| R5-F2.2 | Systemd history, time matching, and status rendering | The installed job omitted `SWEEP_LOG`. Its default log recorded a deferral within the scheduler's last run window. The manual override pointed to a completed block with the same start time. | Changing only the shell override changed the displayed last result from deferred to complete. An explicitly registered custom path correctly took precedence in the separate two-log control. | Resolve the path from the registration or a known scheduler default before applying the existing time checks. |
| R5-F2.3 | Linux schedule-only wrapper and the trailing history it prints | Ran `linux-cargo-sweep.sh status` against the registered custom log and the manual override in R5-F2.2. | The headline kept the systemd failure and the body reported the registered deferral. The unqualified “last run” tail then printed `Sweep complete.` from the unrelated manual log. | Tail the path used for the selected registration and identify that source. If there are two providers, attribute each tail to its registration. |
| R5-F2.4 | launchd and Windows registered history controls | The configured output path or task log differs from the current shell's or invocation's default. | Launchd reads the loaded job's stdout path. On Windows the task supplies the path for the summary and the detailed status, overriding the detailed status parameter when a task exists. Both keep their scheduler result rules. | Preserve registered output paths and keep unidentified history separate. |

Resolve scheduler history inside the registration reader and reuse that path for the Linux tail. An explicit override used when installing should still move the job's log. Where a legacy registration lacks enough information to identify its log, use the established scheduler default when applicable or report that the path is unknown. [Linux path helper](^scripts/sweep-schedule.py#L195) · [Systemd reader](^scripts/sweep-schedule.py#L508) · [Cron reader](^scripts/sweep-schedule.py#L654) · [Linux status wrapper](^scripts/linux-cargo-sweep.sh#L63)

### R5-F3 (medium) — Preview compares every candidate with every earlier candidate

**Defect authority.** The candidate accounting for nested targets can leave a preview waiting a long time for its results. A pair of nested caches with roughly a thousand stale build artifacts is a plausible input, especially on a shared volume under pressure. The defect class is a path membership check implemented by rescanning the growing list of previously selected paths for every candidate. The time probes used distinct sibling artifact paths and real temporary files. [Windows candidate accounting](^scripts/windows-sweep-policy.ps1#L277) · [Unix candidate accounting](^scripts/sweep-report.py#L593)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R5-F3.1 | Native Windows nested-cap accounting in status and dry run | First target's candidate list contained 256, 512, then 1,024 distinct sibling files. The direct accounting probe used the candidate shape passed by the nested-target fixture. | The accounting step alone took 2.74, 10.14, and 40.77 s on build-win. It repeatedly compares each new candidate against the new and earlier batches. The second overlapping target can repeat that work. | Index candidates by path or process them in directory order, with no all-pairs traversal. Preserve the existing byte totals and incomplete-target reporting. |
| R5-F3.2 | Unix allocation scan for incremental, age, toolchain, cap and stale estimates | The same independent paths, scaled to 1,024, 2,048, 4,096 and 8,192 files. | The scan took 0.012, 0.040, 0.156 and 0.566 s. Membership in the current batch is a list scan for each ancestor. This cost also reaches the cap and free-space projections. The previous-pass path sets already use constant-time membership. | Use a set for membership in the current batch. Preserve the ordered traversal and the returned roots. |
| R5-F3.3 | Disjoint Windows plan, target discovery, real cleanup and projections | The native two-target fixture plus its disjoint control. | Disjoint previews use Cargo's summary, real cleanup never runs the credit calculation, and the reporters add one credit per row. The overlap check compares target paths, which number in the worktrees and configured outputs, independent of artifact count. | Keep those paths. |

On Windows, process parents before their descendants for the current batch and index the already credited paths by ancestry. Reuse the existing duplicate, partial-overlap and wholly contained target cases for correctness. A test can count path comparisons or exercise the data structure with a scaled list and a wide timing margin. [Windows preview consumer](^scripts/windows-sweep-policy.ps1#L336) · [Unix cap consumer](^scripts/sweep-report.py#L926)

### R5-F4 (high) — A log that stops accepting writes can prevent scheduled cleanup

**Spec authority.** “Record scheduled results in the existing scheduler logs” and “Cleanup failures return a nonzero exit status.” The fix exists to protect the disk when space is low. The accepted repair decision in review 4 runs the cleanup and reports a logging failure if the log is unavailable. The new cases reach an actual output operation after an append check succeeded, or a status reader that stops at a file-type check. [Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results) · [Review 4 logging repair](./review-4.md#finding-ledger)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R5-F4.1 | Linux scheduled run and final result | Ran the shipped wrapper against a temporary repository with Linux's `/dev/full` as the log. Open succeeds and the first write fails with ENOSPC, as it would on a full log volume. | The empty append check passed. The opening `echo` failed, the wrapper exited 1, and the cleanup engine never started. The existing failure-before-open case reached cleanup. | Attempt cleanup and return an error identifying the unavailable history. Avoid presenting a successful logged outcome. |
| R5-F4.2 | Native Windows scheduled run output | Opened a temporary file for append as the runner does. After the probe closed it, held an exclusive handle while exercising its production `Tee-Object -Append` pipeline with a marker after the first output. | PowerShell started the producer but the file write terminated it before the marker. The shipped preflight-lock fixture still reaches the real cleanup call because its lock is held before the probe. | Handle the write failure without interrupting the cleanup producer. Keep Task Scheduler's failure result for unavailable history. |
| R5-F4.3 | macOS runner's first output to the scheduler | Exercised the shipped Bash wrapper with a temporary cleanup marker and an output descriptor refusing the first write. This used `/dev/full` on Linux to simulate launchd's log descriptor being opened but out of space. | The first bracket exited the wrapper with status 1 before cleanup. The same fixture with a writable output ran the cleanup marker successfully. The runner owns the writes even though launchd opens the log. | Give the cleanup a usable output path or discard unavailable history, and keep the failed logging outcome visible to the scheduler. |
| R5-F4.4 | Windows summary and detailed status readers | Replaced the registered history file with a real directory at the same path. Task Scheduler's result was 1. | Both status functions kept the scheduler result, but the leaf-only probe treated the directory as missing history and printed no located error. The exclusive-handle control reports its error correctly. | Report an existing unusable log with its path, and keep status successful. An absent file can still mean no history. |
| R5-F4.5 | Unix status log parser, cron and launchd | The shipped directory-log fixtures and the Linux wrapper with a registered directory in place of the log. | The shared reader reported “Is a directory” beside the scheduler result. Linux's secondary tail omitted the unusable file, but the status already explained the problem. The journal failure control also reported the source. | Preserve this distinction while making the Linux tail use the registered path. |

Treat the first actual write as a fallible step and keep the sweep independent of a logging sink that later stops accepting output. Reuse the existing failure result and emit a located message when an output channel is still writable. For Windows status, distinguish a missing path from an existing path that cannot supply history. Test the write failure with a controlled failing sink, using temporary data. [Linux runner](^scripts/linux-cargo-sweep.sh#L32) · [Windows runner](^scripts/windows-cargo-sweep.ps1#L67) · [macOS runner](^scripts/macos-cargo-sweep.sh#L19) · [Windows status log readers](^scripts/windows-sweep-schedule.ps1#L210)

### R5-F5 (medium) — An unassessed earlier target can leave a later preview using the roomy cap

**Spec authority.** The allocation plan says “Unknown free space or an unassessed earlier pass on that pool uses the pressure cap and marks that pool incomplete.” The spec asks preview to identify the affected projection when earlier cleanup cannot be assessed. If a target is moved between discovery and a pass, the affected estimate reaches the final volume display, but the same uncertainty can be dropped when selecting the cap for the next target. [Specification](./spec.md#report-the-scope-and-distinguish-estimates-from-results) · [Allocation plan](./plan.md#phase-1-resolve-checkout-and-target-scope)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R5-F5.1 | Unix preview, volume lookup and next target's cap | Used two existing temporary targets on the same volume, a 1 GiB free-space threshold and a controlled initial 5 GiB free. Moved the earlier target out of its discovered path during its dry run and returned a failed age assessment. | Both `--dry-run` and `--status` returned 1 and called the volume incomplete. The lost target used `120GB`. The later target on the same volume received `200GB`. | Use `120GB` on that affected volume and retain the incomplete result. |
| R5-F5.2 | Scope assessment and cap selection | Changed a project-search branch in the earlier checkout to mode 000 and repeated the same test with otherwise readable targets and space. | Preview named the denied branch and marked the volume incomplete. Both targets received `200GB` because scope-wide uncertainty only reached the display. | If earlier cleanup could belong to that pool, carry the uncertainty into cap selection. |
| R5-F5.3 | Known-pool failures, independent volumes, execution and Windows | Existing controls fail an age estimate while its target can still be stat'ed, assess a target on another volume, and return fresh space for actual cleanup. Windows uses its fixed cap. | The known-pool failure takes the pressure cap, the separate volume is measured independently, and real cleanup selects its cap from a fresh reading. Windows has no projected threshold switch. | Preserve these decisions. A failure known to affect an unrelated pool can leave a verified pool's cap unchanged. |

Use the discovered target's pool where available, and carry uncertainty forward when the pool of an earlier assessment can no longer be identified. The display and cap should use the same uncertainty for the pools that assessment can affect. [Preview assessment and cap](^scripts/sweep-report.py#L873) · [Volume rendering](^scripts/sweep-report.py#L1393)

## Blocked Findings

None. Each finding has a repair within scope and needs no author ruling.

## Recurrence

- **R5-F1** is a sibling missed in review 4's R4-F5 install comparison and R2-F2 rollback sweep. R4-F4 validated the later systemd and Windows entries, but the next decisions still received only the first. The additional affected sites are Windows survivor detection and rollback read-back, systemd's install and rollback comparisons, and the unloaded unit projection. The malformed-action and altered-first-action cases remain fixed. [Review 4](./review-4.md#unblocked-findings)
- **R5-F2** is a sibling of review 3's R3-F3. That review checked temporal attribution after opening a log. The earlier sweep missed the Linux readers' selection between the registered log and the caller's override, and the wrapper's independent tail. [Review 3](./review-3.md#r3-f3-medium-schedule-status-can-replace-or-omit-the-latest-scheduler-result)
- **R5-F3** is a performance regression in the Windows overlap accounting added for R4-F1. Review 1's R1-F6 and review 4 checked correctness when candidate paths overlap. The Unix current-batch lookup has the same repeated-scan cost. The prior correctness fixes still hold. [Review 1](./review-1.md#r1-f6-high-preview-counts-a-removed-subtree-again-when-a-later-pass-selects-its-parent) · [Review 4](./review-4.md#r4-f1-high-overlapping-targets-overstate-preview-savings)
- **R5-F4** is a sibling of review 4's R4-F3. The earlier sweep exercised refusal to open a log and refusal to read a regular file. The added controls exercise refusal after open, including the macOS wrapper's first write, and a native path that exists but is a directory. The observed disk-full case applies to the sweep's intended operating conditions. [Review 4](./review-4.md#r4-f3-high-an-unreadable-history-log-can-fail-status)
- **R5-F5** is a sibling of review 1's R1-F7 and the unassessed-pass cases in review 3's R3-F4. Those repairs surface read and traversal failures. The later cap decision still misses failures that the display classifies as affecting all potentially touched volumes. [Review 1](./review-1.md#r1-f7-high-directory-traversal-failures-can-be-reported-as-completed-passes) · [Review 3](./review-3.md#r3-f4-high-a-fingerprint-mirror-setup-failure-aborts-the-whole-preview)

## Input Robustness

Invalid load-bearing inputs should produce a located diagnostic and exclude the unsafe scope or registration change. An existing registration may still be described when part of it cannot be read. The controls below use the direct public fixture entry points and the shipped status wiring.

| Loader or validator | Valid controls and exceptions | Verified refusal and decision |
| --- | --- | --- |
| Git worktree porcelain | The real worktree list preserves spaces, a newline and lock information. Unknown non-ownership attributes are allowed. An absent, prunable path is skipped when confirmed missing. | Empty, missing or repeated paths and unterminated or invalid records fail before any target passes. The fixture checks reused and lost worktrees separately from absent registrations. |
| Cargo JSON and shared field rules | Genuine metadata publishes a target. An empty packages array is valid and distinct from absent packages. Absolute target and manifest paths are the controls. | Unix and native Windows exercise absent, null, wrong type and empty paths, malformed arrays and elements, duplicate load-bearing members, bad or trailing JSON, and nonabsolute paths. Located errors leave the target unpublished. |
| systemd D-Bus JSON | Nonempty executable and argument arrays are the controls. An empty command list keeps a job registered without a command. Unavailable timing is optional. The environment follows the scheduler's last assignment rule. | The command tests exercise missing, null or wrong envelope fields, wrong element types in the first and later entries, empty argv, duplicate keys and invalid or trailing JSON. The environment cases reject null arrays and invalid assignments. A valid additional entry passes validation, then hits the equality defect in R5-F1. Both status renderers preserve the registration when an entry is malformed. |
| systemd unit and cron text | Unit directives accumulate and the empty directive clears preceding commands. The cron parser accepts the recognized current and legacy lines, including escaped percent signs. Unknown or unrelated lines remain in place. | A denied reading remains unknown and stops a schedule change. Unit files with multiple valid effective commands reach the projection in R5-F1. Cron checks the managed-entry count and parses each entry on read-back. Its matched history path defect is R5-F2. |
| launchd plist and loaded status | A real-format property list and loaded response control the argument, directory, environment and log fields. Empty argv and missing loaded args have distinct outcomes. Optional observations can be absent. | Wrong scalar or collection types, invalid argv elements, duplicate XML keys, and truncated or trailing XML give a located problem on the retained job. The restore check compares each domain's effective command and settings against its source file. |
| Windows Task Scheduler objects and command-line arguments | No task, an explicit empty array and a valid single action remain distinct. Valid quoted and expanded launcher paths have controls. Task Scheduler supplies the object array directly. | Absent, null, scalar and malformed elements in any slot give a located diagnostic and retain the task. Repeated recognized arguments are rejected. Blank or missing startup paths have specific controls. Two valid actions are a supported input and reach the equality defect in R5-F1. A valid log path that names a directory reaches the I/O defect in R5-F4. |
| User settings | The absence and empty overrides the shell historically treated as absent take defaults. Valid size units and the Windows numeric range are exercised. | The Unix settings and schedule entry refuse unsupported sizes before any work. Typed Windows parameters reject out-of-range caps. |

## Verification Levels

| User-observable requirement | Evidence and level |
| --- | --- |
| Worktree discovery, shared and external targets, explicit roots and safe exclusions | Level 1. Real temporary Git repositories and Cargo metadata, including a nested independent checkout, symlinks or junctions, a locked detached worktree, an absent path, and Windows preflight's explicit scope. A real Cargo build-script output fixture verifies the excluded target through the shipped plans. |
| Estimated reclaim, capacity thresholds and observed volume changes | Level 1. The two-target and cross-volume cases control capacity readings and record cap arguments. Hard-link and nested-target checks exercise the allocation accounting. Read-only preview and real file removal use temporary targets. R5-F3 and R5-F5 cover the new gaps. |
| Schedule lifecycle, registered settings, result and history | Level 1. Controlled systemd, cron, launchd and Task Scheduler responses reach the public install and status entry points. Windows additionally registers and removes a uniquely named temporary native task. The live Linux schedule-only check matched the missing legacy runner and directory and systemd's exit status 203. Phase 5 holds the required live read-only full preview and shared volume evidence. R5-F1, R5-F2 and R5-F4 cover the new gaps. [Implementation log](./implementation-log.md#live-read-only-status-build-linux) |
| Partial cleanup, build deferral and matched remote dispatch | Level 1. The fixtures record the applied passes, inject permission and process failures, and run staged scripts from older temporary checkouts. Windows uses actual PowerShell and cmd loaders. Linux shell checks cover host-group continuation and return codes. |
| Text status and preview styling | Level 1. Existing plain, bold, and color fixtures check emitted text and style codes, including the schedule result and incomplete estimate. The spec has no terminal emulator or keyboard-specific behavior that needs Level 2 or Level 3. |

| Run | Result |
| --- | --- |
| Linux, `python3 -B scripts/test-sweep.py --durations 5` | 128 passed in 12.82 s. Slowest case 0.89 s. |
| WSL2, same sweep suite from isolated staging | 128 passed in 25.05 s. Slowest case 1.46 s. An initial staging attempt omitted the Windows files used by two Unix transport fixtures. Both passed after staging the complete bundle. |
| macOS, focused copy with stock Python 3.9.6 | 31 passed in 10.71 s, including real Cargo fingerprints, launchd rollback, scheduler policy read-back, and quoters. The full suite's SSH stub-execution limitation on this host is recorded in the OS skill. The recent repair also recorded a broader macOS selection. [macOS host notes](^.claude/skills/os/macos.md#host-conditions-that-look-like-repo-failures) |
| Windows PowerShell 5.1, isolated staging | 45 passed. One directory-read assertion was skipped because the host bypasses the deny access rule. Slowest case 3.07 s. |
| Linux dispatch and syntax | 42 shell checks passed. The Python cross-check suite ran 55 cases with one skip. Bash parsed each sweep entry point and the shared dispatch and preflight scripts. |

The dedicated sweep fixtures are standalone Level 1 drivers. The new reproductions used controlled responses and temporary targets, logs and scheduler fixtures. The implementation log now records three corrected descriptions. [Review 5 record corrections](./implementation-log.md#2026-12-02-fifth-review-corrections)

## Repair

> **started at:** 2026-12-02T07:30:09+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | Schedule verification overlooks additional commands | pending | |
| R5-F1.1 | Loaded systemd command reader and install verification: an extra `ExecStart` after the written command fails install | pending | |
| R5-F1.2 | systemd rollback snapshot and comparison: an added second command is reported as a rollback difference | pending | |
| R5-F1.3 | Unloaded unit file projection keeps the effective command list with reset semantics | pending | |
| R5-F1.4 | Windows action reader and install verification: an extra action fails read-back and recovers | pending | |
| R5-F1.5 | Windows survivor check and XML restoration read-back compare all actions | pending | |
| R5-F1.6 | Cron and launchd controls keep their single-command boundaries | pending | |
| R5-F2 | Linux schedule status can report the wrong log | pending | |
| R5-F2.1 | Cron history and status headline read the installed job's log | pending | |
| R5-F2.2 | Systemd history resolves the path from the registration or scheduler default | pending | |
| R5-F2.3 | Linux wrapper's trailing history tails the registered path and names its source | pending | |
| R5-F2.4 | launchd and Windows registered history controls preserved | pending | |
| R5-F3 | Preview compares every candidate with every earlier candidate | pending | |
| R5-F3.1 | Windows nested-cap accounting has no all-pairs traversal | pending | |
| R5-F3.2 | Unix allocation scan uses set membership for the current batch | pending | |
| R5-F3.3 | Disjoint Windows plan, discovery, real cleanup and projections preserved | pending | |
| R5-F4 | A log that stops accepting writes can prevent scheduled cleanup | pending | |
| R5-F4.1 | Linux runner: first write failure still runs cleanup and returns an error | pending | |
| R5-F4.2 | Windows runner: Tee-Object write failure does not interrupt cleanup | pending | |
| R5-F4.3 | macOS runner: first-write failure still runs cleanup | pending | |
| R5-F4.4 | Windows status readers report an existing unusable log path | pending | |
| R5-F4.5 | Unix status log parser, cron and launchd distinction preserved; Linux tail uses registered path | pending | |
| R5-F5 | An unassessed earlier target can leave a later preview using the roomy cap | pending | |
| R5-F5.1 | Lost earlier target forces the pressure cap on the affected volume | pending | |
| R5-F5.2 | Scope-wide assessment failure reaches cap selection | pending | |
| R5-F5.3 | Known-pool failures, independent volumes, execution and Windows controls preserved | pending | |
