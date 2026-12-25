---
$schema: feature-review.yaml
ready: false
findings:
    - id: R7-F1
      priority: medium
      description: Relative registered log paths are read from the inspecting checkout
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-02T09:07:06+00:00"
spec: 2026-11-01-fix-broken-sweep/spec.md
implemented: true
description: "A **fix** review of `2026-11-01-fix-broken-sweep/spec.md`"
fix: 2026-11-01-fix-broken-sweep/review-7.md
previous: 2026-11-01-fix-broken-sweep/review-6.md
implemented-by: claude/opus
repaired-on: "2026-12-02T09:18:29+00:00"
next: 2026-11-01-fix-broken-sweep/review-8.md
---

# Review 7 · Fix broken Cargo sweep

The fix is **not production ready**. Both previous findings are verified fixed. One new finding covers relative log paths: status can omit the scheduled run's history or read another checkout's history instead. This is a newly found sibling of the earlier log-source findings, not an incomplete repair of their required instances. No author decision is needed.

## Previous Finding Verification

The required instances below are the child rows in the [review 6 repair ledger](./review-6.md#finding-ledger). I also checked the earlier verification tables: reviews 2–6 close the older findings except for the two carried into review 6. No earlier review contains a human ruling, and no separately open earlier finding needs carrying forward.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R5-F2 — Linux schedule status can report the wrong log | R5-F2.2 and R5-F2.8–R5-F2.11; original R5-F2.1 and R5-F2.3–R5-F2.7 controls retained | **verified fixed** | The 156-test Linux run passes the failed manager-property read, explicit-unit override, per-name fallback, loaded and unloaded unit, wrapper, preview, install-message and no-tail cases. Inspection confirms `UnreadableEnvironment` survives to `linux_log_path`; an independent explicit unit value still resolves. Denied crontab and launchd reads, registered absolute paths, separate-provider tails and the no-stdout launchd control pass. The native Windows denied-query reader remains unchanged and propagates errors through `Find-SweepTask`; its previous native suite evidence is recorded in review 6. | None of the required failed-read or shell-override instances. R7-F1 adds a different path representation. |
| R6-F1 — Inherited scheduler log settings are misread or ignored | R6-F1.1–R6-F1.9, including the additional policy-setting control | **verified fixed** | The suite passes all three manager variables containing spaces, strict manager replies, all three crontab variables, assignment ordering and quoting, inline precedence, empty/default fallbacks, public wrapper and preview output, install messages and the actual cron-command replay. `manager_environment` reads the structured string array without shell decoding; `cron_settings` supplies preceding assignments. The guide describes both sources and unknown history. Inspection confirms generated cron entries set all seven policy knobs inline, verification compares those registered values, and rollback retains the whole crontab. Launchd's absolute stdout and missing-stdout controls pass; Windows still reads the task argument. | None of the required inherited absolute-path cases. R7-F1 is a newly found sibling, not a partial repair of these cases. |

R5-F2.11's additional unloaded-unit instance is checked by `test_an_unloaded_unit_reads_its_log_from_an_answering_manager_only`: an answering manager supplies its log, a failed read produces unknown history, and no manager uses the default. R6-F1.9's policy-setting instance is checked by `test_cron_inline_settings_override_the_crontabs` and the generated entry: a crontab-wide cap cannot override the installed inline cap. Neither requires a new decision.

## Unblocked Findings

### R7-F1 (medium) — Relative registered log paths are read from the inspecting checkout

**Defect authority.** The repository's scheduler readers open a registered relative log path without supplying the directory in which the scheduled job opens it. A plausible configuration, `SWEEP_LOG=logs/sweep.log just install-sweep`, succeeds, and the Linux scheduled runner writes `primary/logs/sweep.log`. Running status from a linked worktree instead reads `linked/logs/sweep.log`, or reports no history if that file is absent. This also violates the spec's requirement to inspect the actual registration and show its “last result where available.” [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

The defect class is **a persisted path being used without the execution directory that gives it its identity**. Its relative spelling is valid; preserving the string does not preserve which file it names.

I reused `ScheduleTests`' temporary primary and linked worktrees and controlled schedulers. With only `SWEEP_LOG` changed to `logs/sweep.log`, installation returned 0. Replaying the registered Linux command from its registered directory created a real completed-run log in the primary. From the linked worktree, status initially found no history. After putting an unrelated deferred-run log at the same relative path in the linked worktree, both shipped entry points returned 0 and displayed:

```text
Cron entry loaded | Next daily at 04:00 | Last result: deferred: build processes were active (2026-12-01T04:00:00+00:00)
  Log        logs/sweep.log
--- last run: Cron entry log logs/sweep.log ---
```

`sweep.sh --status` displayed that same incorrect result in its schedule section. No second log is necessary to reach the defect: without it, the completed scheduled run is simply missing. A previous manual run using the same relative filename is enough to supply the misleading history.

The sweep covers every scheduler history reader and follows its chosen path into results, warnings, detail, tails and installation output:

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R7-F1.1 | Linux loaded unit environment → `registered_log_run` | Independently set `SWEEP_LOG=logs/job.log`, `XDG_STATE_HOME=logs`, or `HOME=logs` in the fixture's registered unit; run its real command. | Each run creates its completed log under the primary. Inspection from the linked worktree reads the linked deferred log instead. | Resolve the effective log against the job's execution base before reading it. |
| R7-F1.2 | Linux manager environment → loaded and unloaded unit log identity | The same three settings, one at a time, supplied only by the manager. | Loaded status reads the linked deferred log; the unloaded branch also exposes the unresolved relative log. | Keep the manager values and their execution base together; an unloaded registration must not advertise a path relative to the inspecting checkout. |
| R7-F1.3 | Inline cron environment → log identity | The same three settings in a managed `env` command, one at a time. `SWEEP_LOG` is also passed through the public install operation. | The actual runner writes under the primary; inspection reads the linked deferred log for all three settings. | Use the file the registered command writes. |
| R7-F1.4 | Crontab-wide environment → log identity | The same three quoted assignments placed above the managed entry, one at a time. | Correct inheritance selects a relative string, but status opens it from the linked worktree. Actual command replay produces the completed primary log. | Apply the same execution-base rule after inherited and inline values are combined. |
| R7-F1.5 | Linux on-disk unit reader | Unload each relative-path unit from R7-F1.1 while retaining its file. | `inspect_systemd` returns the relative path unchanged. It does not read history in this branch. | Give the displayed path its job base, or explicitly report an unknown location when the base cannot be established. |
| R7-F1.6 | Unix history classification, time reconciliation, headline and warning decision | Completed primary log and unrelated linked deferred log; remove the linked log as a second case. | Cron's `last_result` and warning follow the linked log. Systemd supplies that file to reconciliation/history; launchd also classifies the linked run. Without that file the available primary history is omitted. | All decisions must consume the registered job's file; a time or exit-code match cannot repair a wrong source path. |
| R7-F1.7 | Unix public status, manual preview schedule section, `Log` detail, Linux tail and install confirmation | Run the shipped Linux wrapper and `sweep.sh --status` from the linked worktree after relative-path installation. | Both report the unrelated deferral. Detail and install show only `logs/sweep.log`; the Linux tail reads that path from the linked worktree. | Display and read one resolved job-log identity across every consumer. |
| R7-F1.8 | macOS loaded stdout reader → outcome reconciliation | Install the fixture with `SWEEP_LOG=logs/job.log`, retain a completed primary log and a deferred linked log, and inspect from the linked worktree. Independently bootstrap temporary real launch agents with absolute and relative stdout paths on the declared macOS host. | The public reader reports the linked deferral as `last_result`. Real launchd accepts both forms, writes the relative file under `WorkingDirectory`, and reports `stdout path = logs/run.log` without expanding it. | Resolve the reported stdout path against the registered job directory. This is a supported scheduler representation, not a fabricated malformed reply. |
| R7-F1.9 | Native Windows action reader, preview summary and detailed status/tail | On build-win, give the public reader a fixture action with a primary working directory and `-LogPath "logs\sweep.log"`; run the readers from a different temporary checkout. Change only the argument to the absolute primary log for the control. | `Get-SweepScheduleState` preserves the relative string. `Get-SweepScheduleSummary` says `Last logged deferred`; `Write-SweepScheduleStatus` tails the other checkout's deferred log. The absolute control says `Last logged finished` and tails the primary log. | Resolve the registered task's log against its job base before either history consumer uses it; retain Task Scheduler's own result. |
| R7-F1.10 | Default/absolute paths and unknown-source controls | Existing default logs, explicit absolute logs, absolute paths containing spaces, failed environment reads, launchd with no stdout path, and an unloaded launchd plist. | Linux suite controls pass. Additional Linux absolute controls return the primary completion; native Windows's absolute control returns the primary completion. The real macOS absolute-path job exits 0 and writes its intended file. An unloaded launchd plist makes no history read; no stdout path remains explicitly unavailable. | Preserve these clean paths and unknown states. No extra scheduler query or log lookup is needed for them. |
| R7-F1.11 | Registration verification, rollback and dispatch controls | Trace `_verify`, `_restored_differences`, `Get-SweepActionDifference`, and the Unix/Windows dispatchers with the same relative argument. | Registration comparisons faithfully retain the configured string; they do not establish its file identity. Rollback preserves it, and dispatch does not resolve it before the history readers. These paths make no independent history-source decision. | Keep comparison and rollback semantics. Establish the base at the history boundary instead of changing dispatch or adding a new path interpretation to each consumer. |
| R7-F1.12 | macOS installation's log-directory preparation; Linux/Windows runner controls | Install from the linked worktree with `SWEEP_LOG=logs/job.log` and neither checkout holding `logs/`. | The macOS installer returns 0 in the controlled scheduler fixture and creates only `linked/logs/`, although the loaded job's working directory is the primary. Linux's real runner replays create the primary log directory correctly; Windows prepares its log parent during the task run rather than installation. | Prepare the same resolved parent that launchd will use. Normalize once before directory creation and registration; retain the Linux runner's correct base. |

The relative `SWEEP_LOG` and `-LogPath` forms are the practical cases. Relative `XDG_STATE_HOME` and `HOME` are unusual; they are included because the same resolver consumes them, not as separate feature requests. This is medium priority: the problem affects custom path settings and history reporting, and the acceptance criteria do not name relative log paths.

Recommend giving scheduled history one absolute path before preparing its directory, reading, displaying or classifying it. For generated jobs, preserve the existing behavior that a relative log is under the primary checkout; normalize explicit configured log paths there during install. Existing Linux jobs need the runner's actual base: the no-root runner changes to its own checkout, while an explicit-root legacy run keeps its scheduler directory. Use the registered working directory for launchd and Windows. If a legacy registration's base cannot be established, report unknown history rather than borrowing the inspecting checkout. This is a bounded path-base correction; it needs no shell evaluator, new configuration, or general path-resolution framework. Add in-process relative/absolute controls and one Linux wrapper case, and explain the base in the guide.

Source sites: repository scheduler [Linux log resolver](scripts/sweep-schedule.py#L224), [loaded and unloaded systemd inspection](scripts/sweep-schedule.py#L616), [cron inspection](scripts/sweep-schedule.py#L805), [launchd inspection](scripts/sweep-schedule.py#L967), [history tails](scripts/sweep-schedule.py#L277), and native Windows [registered log selection](scripts/windows-sweep-schedule.ps1#L195) and [history consumers](scripts/windows-sweep-schedule.ps1#L235).

## Blocked Findings

None. R7-F1 has a repair within the existing contract. There is no pending author ruling or post-cycle decision.

## Recurrence

R7-F1 is a **new sibling** of review 5's R5-F2 and review 6's R6-F1. Their original shell-override, failed-read and inherited absolute-path cases are fixed. Those sweeps followed environment values into the history source, but did not check the execution directory needed to interpret a relative value. The missed sites are the Linux resolver, launchd stdout reader and native Windows task log reader, with every downstream consumer enumerated above.

Review 2's R2-F4 and review 3's R3-F3 addressed outcome classification and stale-history reconciliation; review 4's R4-F3 addressed unreadable history. Their mechanisms do not correct a wrong file identity. I compared the new finding with all six earlier reviews; no other earlier finding covers this remaining input.

Successive log-source repairs are accumulating interpretation machinery. Keep the boundary explicit: a history source is an absolute file identity or an explained unknown location. Do not expand this repair into emulation of arbitrary scheduler commands or shell syntax. That boundary and the limited harm support medium priority here.

## Input Robustness Matrix

Default outcome for an unreadable or invalid scheduler reply: retain the registration, name the failed source, and withhold history whose identity is unknown. A registration-changing operation must not treat an unreadable registration as absent. Exceptions are known empty environments, absent/empty runner variables using their fallback, and an explicitly empty command collection meaning a registered job with nothing to run.

The shared manager/unit JSON reader rejects duplicate keys, truncated JSON and trailing content. Through public `inspect`, I additionally checked the manager environment array with absent `data`, explicit null, a number, one invalid element beside a valid element, every element invalid, and an empty array, plus a valid absolute-log control. Every invalid shape produces a located unknown-history reason; empty is a known default. The full fixture run covers the same shared validators through unit commands/environment, Cargo metadata, and plist registration shapes. There is no silent element filtering in the changed environment reader.

For environment strings, the load-bearing row is `SWEEP_LOG` / `XDG_STATE_HOME` / `HOME`: absent and empty fall through; literal absolute paths and paths containing spaces work; explicit values override inherited ones; unavailable manager data remains unknown. Crontab assignment order, quotes, blank/comment lines and unrelated commands pass. R7-F1 supplies the remaining relative-string column across every source and its consumers. String assignments do not have a separate typed-null or collection-element form; those shapes belong to the structured environment loader already checked above.

The review also checked the permissive-default patterns at the relevant readers. `manager_environment` no longer returns `{}` on failure, `linux_log_path` checks `UnreadableEnvironment` before its known-empty fallback, and `_environment_entries` validates every entry before constructing a dictionary. The remaining failure is path interpretation, not a missing/null/type coercion.

## Spec Coverage and Verification

| Requirement | Verification level and evidence | Assessment |
| --- | --- | --- |
| Primary-first worktree order, spaces, locked/detached and stale entries, independent clone boundaries, explicit roots and preflight scope | Level 1: real temporary Git/Cargo fixtures and recorded cleanup arguments in the Linux suite; existing native evidence and code inspection for Windows. | Pass; no new scope defect found. |
| Shared/external targets, selected users, nested/overlapping candidates and hard links | Level 1: temporary filesystem fixtures, shared allocation accounting and real deletion controls. | Pass. |
| Target-volume cap after earlier passes, incomplete projections and shared APFS capacity | Level 1: controlled capacity changes, lost-target and unreadable-capacity cases; APFS container controls. | Pass. |
| Stale-cache age, bounded search, checkout/target protection and uncertain safety checks | Level 1: temporary marked caches and permission/scope controls. | Pass. |
| Read-only preview, artifact age, cleanup failures, active-build deferral and observed space change | Level 1: real Cargo sweep fixtures, timestamp checks, output failure fixtures and controlled races. | Pass. |
| Durable schedule anchor, later-added worktrees, legacy migration, provider replacement and restoration | Level 1: controlled schedulers plus actual registered-command replay in temporary repositories. | Pass for reviewed lifecycle cases. |
| Actual registration, last result and registered history in status | Level 1: public scheduler APIs and shipped Linux entry points; native Windows readers; real temporary launchd output-path control. | Previous cases pass; relative history remains wrong under R7-F1. |
| Matched caller-version remote scripts, old fallback checkout and host-group failure | Level 1: shipped dispatcher fixtures, command/bundle assertions and propagated exits. | Pass in the Linux run; earlier native/macOS results remain recorded in prior reviews. |
| Live read-only inspection on build-linux | Phase 5's implementation-log record and the earlier live scheduler inspection. | Existing evidence covers the acceptance check. No live sweep schedule was repaired or production cleanup run in this review. |

The spec has no keyboard, terminal input encoding or emulator rendering requirement requiring Level 2 or Level 3. These command, scheduler and filesystem behaviors are appropriately verified at Level 1. This fix changes Python, shell and PowerShell, so the dedicated shipped drivers are the applicable suites; no Rust package test or lint run was needed for this review.

| Review verification | Result |
| --- | --- |
| `python3 -B scripts/test-sweep.py --durations 12` | 156 passed in 14.836 s. Slowest 0.910 s; none reached 5 s. Local load average was 0.93 on 16 logical cores. |
| Previous failed-read and inherited-environment controls | Passed in the full suite; the extra public manager shape matrix also passed. |
| Relative history sweep | Twelve independent Linux source/variable cases replayed the real runner and reproduced the wrong-file read; unloaded-systemd controls, public Linux wrapper and preview, and public launchd inspection were also checked. |
| Native Windows probe on declared `BUILD_WIN=build-win` | Relative registered log reads the inspecting checkout's deferred history through both status forms; absolute control reads the primary's finished history. Temporary script staging removed. This was a focused probe, not another full native suite run. |
| Real launchd probe on declared `BUILD_MACOS=bolt` | Temporary unique jobs in `gui/501` accepted absolute and relative stdout paths, wrote the intended file under the working directory, and exited 0. `launchctl print` retained the relative spelling. Both jobs were unloaded and staging removed. An initial attempt in the user domain rejected both control and edited jobs, so that attempt was not used as evidence. |
| Bash syntax for both runners, sweep launcher, dispatcher, Cargo-path helper, installer helper and preflight | Passed. |
| Python syntax for scheduler, reporter, scope and fixture driver | Passed without writing bytecode. |
| `git diff --check` | Passed; Git also emitted the existing PowerShell line-ending notices. |

`BUILD_WSL=build-wsl` was also declared; no `BUILD_LINUX` was declared. No WSL2 rerun was needed to establish this path-base defect. Cross-OS release proof remains CI's responsibility, not a readiness finding.

I corrected the implementation log's unconditional Windows registered-history claim in place and added a dated note with the native relative/absolute verification. I also recorded launchd's verified relative-output behavior in the macOS skill. Neither record update is an additional finding. The spec and the previous review's implementation claims are unchanged; only its `next` link is added.

## Repair

> **started at:** 2026-12-02T09:18:29+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R7-F1 | Relative registered log paths are read from the inspecting checkout. **Defect class:** a persisted path is used without the execution directory that gives it its identity, so a relative value is opened from wherever the inspecting process runs | fixed | All twelve children are fixed or clean, and no discovered defect remains open. `anchored_log` in `scripts/sweep-schedule.py` turns a log path plus the job's execution base into an absolute path. When the path is relative and the base is unknown it returns no path and a reason. Absolute paths come back unchanged. `linux_job_log` (Linux), `inspect_launchd` (macOS) and `Resolve-SweepJobPath` in `scripts/windows-sweep-schedule.ps1` (Windows) apply that rule, so every history consumer reads one absolute `entry.log` or `HistoryLog`. **Smallest repair chosen:** no shell evaluator, no new configuration, and dispatch is unchanged. Install stores a relative `SWEEP_LOG`/`-LogPath` under the registered directory, and status anchors an existing relative registration at the history boundary. **Decision:** where no working directory is registered, the job's directory is reported as unknown. The alternative was to assume each scheduler's default (home for systemd and cron, `/` for launchd, `system32` for Task Scheduler); unknown was chosen because the review asks for an explained unknown over a borrowed base. Mutation check: with `linux_job_log` and `anchored_log` restored to pass-through, `python3 -B scripts/test-sweep.py -k relative` fails every new Linux and launchd case. |
| R7-F1.1 | Linux loaded unit environment → `registered_log_run`: relative `SWEEP_LOG`/`XDG_STATE_HOME`/`HOME` resolve against the job's execution base | fixed | `registered_log_run` now calls `linux_job_log`. The runner computes `log_path` as a string, runs `cd -- "$repo_root"` (the physical `scripts/..`) when it has no roots, and only then opens the log. So the base is the parent of the realpath of the registered runner's `scripts` directory. Test: `test_a_relative_systemd_log_is_read_in_the_jobs_checkout_never_the_inspecting_one`, unit cases for all three variables. Each runs from the linked worktree with a decoy deferred log there and asserts the primary's completed run and its absolute path. The same test replays the real runner with `SWEEP_LOG=logs/real.log`, which writes `primary/logs/real.log` and leaves nothing in the linked worktree. |
| R7-F1.2 | Linux manager environment → loaded and unloaded unit log identity: keep values and execution base together; unloaded unit never advertises an inspector-relative path | fixed | Same test, manager cases for all three variables, loaded and unloaded. The unloaded branch of `inspect_systemd` now calls `linux_job_log`, so it shows the primary's absolute path. |
| R7-F1.3 | Inline cron environment → log identity: use the file the registered command writes | fixed | `inspect_cron` → `registered_log_run` → `linux_job_log`. Test: `test_a_relative_cron_log_is_read_in_the_jobs_checkout_never_the_inspecting_one`, inline cases for all three variables. With the job's log removed, `last_result` is None and the decoy is still not used. |
| R7-F1.4 | Crontab-wide environment → log identity: same execution-base rule after inherited and inline values combine | fixed | Same cron test, crontab-wide cases for all three variables; the base is applied after `cron_settings` and inline values combine. One existing cell in `test_cron_settings_reach_the_entry_as_cron_reads_them`, `"SWEEP_LOG" = " /q d.log "`, keeps its leading space, so it is relative. It now expects the primary-anchored path: the runner opens `<primary>/ /q d.log `, so the old expectation was the defect. |
| R7-F1.5 | Linux on-disk unit reader: displayed path gets its job base or an explicit unknown location | fixed | The unloaded-unit-file cases in the systemd test show the primary's absolute log and read no history. `test_a_legacy_relative_log_is_read_in_its_working_directory_or_left_unknown` covers a legacy job with explicit roots. With a registered directory, the log resolves there. Without one, history is unknown with a reason and the inspector's file is not read. |
| R7-F1.6 | Unix history classification, time reconciliation, headline and warning consume the registered job's file | fixed | `last_logged_run`, `reconcile`/`started_within`, cron `last_result`, `legacy_launchd_run` and the headline and warning all read the resolved `entry.log`. The cron, systemd and launchd tests assert `last_result`, the headline and the warning through `assert_reads_job_log`. |
| R7-F1.7 | Unix public status, preview schedule section, `Log` detail, Linux tail and install confirmation share one resolved identity | fixed | `test_the_linux_status_wrapper_and_preview_from_a_linked_worktree_read_the_jobs_relative_log` runs the linked worktree's `linux-cargo-sweep.sh status` and `sweep.sh --status`. Both show the primary's completed result and the absolute `Log`; the `history_tails` header names it; neither output contains the decoy. The install `Log:` line is covered under R7-F1.12. `sweep-report.py` and `_settings_details` never compare the shell's `SWEEP_LOG` with the registered value, so the absolute registered value adds no spurious settings difference. |
| R7-F1.8 | macOS loaded stdout reader → resolve relative stdout path against the registered `WorkingDirectory` | fixed | `inspect_launchd` anchors `stdout path` at the loaded `working directory`; without one, history is unknown with a reason and launchd's own `Last result` is kept. `legacy_launchd_run` gets the resolved path. Test: `test_a_relative_launchd_stdout_path_is_read_in_the_jobs_working_directory`, covering bracketed and unbracketed logs and the no-working-directory case. The fake `launchctl` now omits `working directory` when the job has none. On bolt (macOS, Python 3.9.6), the launchd and install classes ran: 16 tests, OK. |
| R7-F1.9 | Native Windows action reader, preview summary and detailed status/tail resolve `-LogPath` against the task's job base | fixed | `Resolve-SweepJobPath` treats only `C:\…` and UNC paths as absolute; `\x` and `C:x` are handled as drive-relative. `Get-SweepScheduleState` keeps the registered `LogPath` and adds `HistoryLog`/`HistoryUnknown`, which `Get-SweepScheduleSummary` and `Write-SweepScheduleStatus` (including the tail) read. Test case "a relative -LogPath is read in the task's working directory, never where status runs" sets the location and process directory to a checkout holding a decoy. It covers relative, absolute and no-working-directory paths (unknown history, Task Scheduler result still shown, no tail) and the `\`, `c:`, `D:` and UNC forms. Rerun on build-win: 52 passed, 0 failed. |
| R7-F1.10 | Default/absolute paths and unknown-source controls stay unchanged | clean | `anchored_log` and `Resolve-SweepJobPath` return an absolute path unchanged, and an unknown source stays unknown before any anchoring (`linux_job_log` returns `linux_log_path`'s None result as it is). The existing default, absolute, space-containing, failed-read, launchd-no-stdout and unloaded-plist tests pass unmodified in the 162-test Linux run and the 52-case Windows run. The one changed cell is relative input (R7-F1.4). |
| R7-F1.11 | Registration verification, rollback and dispatch keep their string-comparison semantics | clean | `_verify`, `_restored_differences`, `policy_differences`, `Get-SweepActionDifference` and the dispatchers are unchanged. Install-time normalization runs once in `registered_environment(settings, env, directory)`, which feeds both registration and verification, so verification compares the same string. Windows `LogPath` stays the registered string. Existing restore and verification tests pass. |
| R7-F1.12 | macOS installation prepares the log parent that launchd will use; Linux runner base retained | fixed | `registered_environment` stores a relative `SWEEP_LOG` under the registered (primary) directory, and `launchd_log_path(environment)` reads it from there. `os.makedirs`, `StandardOutPath`, the registered `SWEEP_LOG`, verification and the install `Log:` line therefore name one path. Windows `Install-SweepSchedule` does the same and refuses a `-LogPath` it cannot resolve. The Linux runner is unchanged. Tests: `test_a_relative_sweep_log_is_installed_under_the_primary_checkout`. macOS creates `primary/logs`, not `linked/logs`, and the plist and `SWEEP_LOG` are absolute; systemd and cron installs pass `_verify`. Windows: "install registers a relative -LogPath under the primary checkout". |

### Outcome

**Complete**, in about 15 minutes (09:18–09:34 UTC).

| Parent findings | Fixed | Already fixed | Blocked | Unresolved | Disputed |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 0 | 0 | 0 | 0 |

There are no open findings or child rows. No Rust package changed, so no package-area `just test`, `just lint` or `just cross-check` applies. The shipped Python, shell and PowerShell suites are the applicable gates:

| Command | Result |
| --- | --- |
| `python3 -B scripts/test-sweep.py --durations 12` | 162 passed in 15.2 s; slowest 0.94 s; load average 1.3 |
| `scripts/test-sweep-windows.ps1` on build-win (`powershell.exe` 5.1, every top-level file in `scripts/` staged in `%TEMP%`) | 52 passed, 0 failed, 1 assertion skipped (the existing deny-ACE skip); staging removed |
| `bash -n scripts/*.sh`; `ast.parse` of the scheduler, reporter, scope and fixture scripts | Passed |
| `git diff --check` | Passed; only Git's existing line-ending notices |
| Mutation check: pass-through resolver, `test-sweep.py -k relative` | Every new Linux and launchd case fails |
