---
$schema: feature-review.yaml
ready: false
findings:
    - id: R5-F2
      priority: high
      description: Linux schedule status can report the wrong log
      result: fixed
    - id: R6-F1
      priority: high
      description: Inherited scheduler log settings are misread or ignored
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: true
created: "2026-12-02T08:43:16+00:00"
spec: 2026-11-01-fix-broken-sweep/spec.md
implemented: true
description: "A **fix** review of `2026-11-01-fix-broken-sweep/spec.md`"
fix: 2026-11-01-fix-broken-sweep/review-6.md
previous: 2026-11-01-fix-broken-sweep/review-5.md
next: 2026-11-01-fix-broken-sweep/review-7.md
implemented-by: claude/opus
repaired-on: "2026-12-02T08:54:37+00:00"
---

# Review 6 · Fix broken Cargo sweep

The fix is **not production ready**. Four previous findings are verified fixed. R5-F2 is partially fixed: its original shell-override reproductions pass, but a failed read of the systemd manager's environment still makes status guess a log. R6-F1 covers new siblings: supported systemd escaping and crontab-wide settings can also select the wrong log. Both repairs fit the specification and need no author decision.

## Previous Finding Verification

The required instances are the child rows in the [review 5 repair ledger](./review-5.md#finding-ledger), including its additional repair discoveries. I read the earlier reviews; none contains author rulings. No earlier finding remains open separately from those already verified in review 5. The previously carried scheduler finding R2-F2 also retains its denied-read, survivor-reporting, and rollback controls in the current suites.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R5-F1 — Schedule verification overlooks additional commands | R5-F1.1–R5-F1.6 | **verified fixed** | The Linux suite passes extra-command install rejection, rollback comparison, unloaded-unit accumulation/reset, and the extra cron-command controls. The native Windows suite passes added-action install rejection with and without a prior task, survivor comparison, and changed restoration read-back. Inspection confirms ordered commands/actions reach the equality decisions; launchd retains its single argument vector per domain. | None. |
| R5-F2 — Linux schedule status can report the wrong log | R5-F2.1–R5-F2.7 | **partially fixed** | The original cron and systemd shell-override cases, registered-path tails, separate-provider tails, install messages, launchd stdout-path and no-stdout cases pass. Windows continues reading its registered task log. However, the R5-F2.2 ledger claims that an unreadable **manager** environment leaves the log unknown. Its test patches `_bus_environment`, which reads the **unit** environment. A separate failed `systemctl --user show-environment` response still selects the default log and displays its unrelated complete run. | Carry R5-F2 for the failed manager read. R6-F1 is a new sibling covering supported representations and crontab inheritance, rather than another failure of the original shell-override reproduction. |
| R5-F3 — Preview compares every candidate with every earlier candidate | R5-F3.1–R5-F3.3 | **verified fixed** | The native 512-candidate comparison-count case passes in 0.79 s, including duplicate spellings and an enclosing candidate. The Unix 16,384-candidate case passes; `Allocation.scan` uses a set for current-batch membership. Nested-target totals in either order, whole-target containment, disjoint summaries, actual cleanup and volume-change controls pass. Neither candidate loop rescans every earlier candidate. | None. |
| R5-F4 — A log that stops accepting writes can prevent scheduled cleanup | R5-F4.1–R5-F4.8 | **verified fixed** | The Linux suite passes `/dev/full`, closed output, unavailable initial log, trim failure, macOS-runner relay, and Python output-guard cases, including cleanup-completed markers and preserved cleanup failure codes. Native Windows passes writes refused after opening, initial exclusive lock, directory-log status, absent-log control, real temporary artifact removal, and partial-failure recording. The runner keeps draining output after the recording sink fails. | None. |
| R5-F5 — An unassessed earlier target can leave a later preview using the roomy cap | R5-F5.1–R5-F5.5 | **verified fixed** | Lost earlier targets now retain their discovered volume identity. Both preview modes take the pressure cap on that volume; an independent volume retains its roomy cap. Scope-wide failure, unreadable capacity, APFS container siblings, and execution's fresh-reading controls pass. `Preview.uncertain` supplies both cap selection and incomplete-volume rendering. Windows remains size-only. | None. |
| R5-X1 — Fingerprint snapshot fixture can report spurious timestamp restoration | Additional repair-ledger row | **verified fixed** | The fingerprint snapshot/restoration case and the real Cargo nested-fingerprint case pass in the Linux run. Inspection confirms traversed directories are captured after their listing, and the fixture supplies the stated directory access-time condition. | None. |

## Unblocked Findings

### R5-F2 (high) — Linux schedule status can report the wrong log

**Spec authority.** Status must inspect the actual registration and show its “last result where available.” The required R5-F2.2 repair-ledger instance also claims that an unreadable manager environment makes the log path unknown. The implementation instead treats a failed manager query as an empty environment, so status can read an unrelated log. [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

The defect class is **a failed input read being converted into a valid empty input before a dependent identity is chosen**. This is a partial repair of R5-F2, not a new ID for the same remaining instance.

I copied the shipped scheduler fixture, installed its timer with no unit-level `SWEEP_LOG`, and gave the manager a custom log containing a deferred run. The default log contained a complete run. Changing only the manager-environment response to exit 1 made status select the default log, display `Last logged: complete`, and tail that log without reporting the failed query. A transient connection failure after the earlier unit queries is enough to reach this path. The same result reaches the shipped `linux-cargo-sweep.sh status` and `sweep.sh --status` commands through controlled tools on `PATH`; both return 0.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R5-F2.2 | Systemd manager environment → registered log identity | Successful unit reads, then a nonzero `show-environment` result; manager's actual custom log differs from the default. | `manager_environment` returns `{}`; the default is presented as the registered log. No located query error is retained. | Preserve unavailable versus empty. If the log depends on the unreadable manager environment, report the unknown path and reason while retaining the available scheduler result. |
| R5-F2.8 | Preview and schedule-only descriptions, last-result reconciliation, history tail, install's log message | Feed the same failed reader into the existing registration consumers. | Preview and schedule-only status expose the guessed path and unrelated history; the tail follows it. Install also obtains `installed.log` through this reader and can print the guessed path. | Every consumer must use a known registered path or the explicit unknown state. Do not attach unrelated history. |
| R5-F2.9 | Unit-environment reader control | Existing malformed `Environment` response and valid unit `SWEEP_LOG` with a failed manager query. | Malformed unit environment reports an unknown log. An explicit unit log still identifies the correct file despite manager-query failure. | Preserve both controls: an independent explicit path need not become unknown. |
| R5-F2.10 | Other scheduler-read failures | Existing denied crontab, launchd query and native Task Scheduler query fixtures. | Unknown registrations remain visible; install does not treat them as absent. | Preserve those error paths. They do not use the new empty-manager fallback. |

Recommend returning a distinct unavailable result with the command's error from the manager reader. Resolve an explicit unit log independently; otherwise withhold history when its path cannot be established. Status should remain available. This needs no scheduler mutation or new configuration. [Manager reader](^scripts/sweep-schedule.py#L453) · [Log resolution](^scripts/sweep-schedule.py#L213) · [Systemd consumer](^scripts/sweep-schedule.py#L610)

### R6-F1 (high) — Inherited scheduler log settings are misread or ignored

**Spec authority.** Status must inspect the actual registration and show its “last result where available.” The installer must preserve unrelated cron entries, so an existing crontab's environment settings remain relevant to the appended job. Supported scheduler configuration can redirect the runner's log while status reports a different file. This is a new sibling of R5-F2. [Specification](./spec.md#bind-the-schedule-to-a-durable-checkout)

The defect class is **discarding or failing to decode supported inherited environment settings before choosing the history source**. The affected values are `SWEEP_LOG`, `XDG_STATE_HOME`, and `HOME`; all three determine the runner's log path.

Systemd's `show-environment` emits shell escaping for values containing spaces. For example, the response is `SWEEP_LOG=$'/home/me/sweep logs/job.log'`. The new reader keeps the dollar sign and quotes as literal filename characters. This is the documented output of the command, rather than a malformed input. [Official systemctl documentation](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#show-environment)

A crontab can set variables before a job, for example `XDG_STATE_HOME="/home/me/job state"`. The installer preserves that line and appends the managed sweep entry, which inherits it. `inspect_cron` reads only assignments inside the command's `env` invocation. Cron's documented environment assignments also allow overriding `HOME`. [Cronie's crontab documentation](https://github.com/cronie-crond/cronie/blob/master/man/crontab.5)

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R6-F1.1 | Systemd manager-environment reader and log resolver | For each of `SWEEP_LOG`, `XDG_STATE_HOME`, and `HOME`, replace the fixture's raw assignment with systemd's dollar-single-quoted representation of the same path containing spaces. | Install returns 0 but prints a `Log:` path containing literal `$'…'`. Status reads no deferred history from the existing real file. For directory settings, the filename is appended after the retained closing quote. | Decode the supported representation, or read a structured representation of the manager environment. Preserve the real path and its history. |
| R6-F1.2 | Crontab reader and log resolver | Independently place a quoted `SWEEP_LOG`, `XDG_STATE_HOME`, or `HOME` assignment before the managed row; retain the normal unrelated `MAILTO` assignment. | Install preserves the assignments. Running the installed command with that inherited environment creates the expected custom log and exits 0. Status and install's `Log:` line still name the account's default log. | Account for preceding crontab assignments, then let the command's explicit environment override them. |
| R6-F1.3 | Status headline, warning decision and preview schedule section | Custom cron log says complete; default log says deferred. Run the shipped wrapper and manual preview against the same controlled crontab. | Both display the unrelated deferral as `Last result`; `describe` bases its warning on that result. With an explicit command-level `SWEEP_LOG`, the control correctly displays complete. | Read the custom log and derive the result and warning from that source. |
| R6-F1.4 | Registered-log detail, schedule-only tail and install confirmation | Reuse both inherited-source reproductions without changing the logs. | The detail and installation message expose the wrong path. Cron tails the unrelated default log; escaped systemd paths produce no tail. | Use the same correctly resolved identity for every projection of the registration. |
| R6-F1.5 | Unit-level environment and inline cron environment controls | Install with explicit `SWEEP_LOG` containing spaces; retain different inherited settings. | Existing unit JSON environment values preserve spaces. Explicit `env SWEEP_LOG=…` on the cron command selects the correct log. Both controls pass. | Preserve explicit-setting precedence and avoid applying shell decoding to already decoded JSON strings. |
| R6-F1.6 | Default and empty-setting controls | Existing no-setting fixtures, plus the runner's `${VAR:-fallback}` contract for empty strings. | The generated cron job with no preceding assignment uses `HOME/.local/state`; empty `SWEEP_LOG` falls through to the state directory. | Preserve those defaults. Do not make missing and unreadable scheduler information equivalent. |
| R6-F1.7 | macOS and native Windows history-source controls | Registered launchd stdout path and task `-LogPath` differ from the inspecting shell's defaults. | Existing launchd and native task fixtures select their registered files. Launchd with no stdout path reports no log rather than borrowing the shell's. | Preserve these readers; they do not parse systemd or crontab environment syntax. |
| R6-F1.8 | Sweep guide and resolver docstring | Compare the crontab reproduction with the statements that cron “never passes” `XDG_STATE_HOME` and “passes none.” | Both statements are false for an ordinary crontab environment assignment preserved by install. | Explain the supported inherited settings and the fallback when the path is unknown. |

The sweep follows each history identity into the headline, warning decision, separate logged-history detail, source-path detail, trailing history and installation confirmation. Manual cleanup settings and target discovery continue reading the manual invocation's environment; they are not registration readers and need no change.

Recommend reading the systemd manager environment through its structured D-Bus property, reusing the existing strict string-array validation, rather than adding a shell evaluator. For cron, retain the literal assignments in effect at each managed row and apply inline overrides afterward. Where a source cannot be established, use the existing unknown-history presentation. Add a control and an edited case through each public status entry point; keep the field combinations in process. Update the guide and fixture responses in the same repair. [Environment reader](^scripts/sweep-schedule.py#L453) · [Cron reader](^scripts/sweep-schedule.py#L722) · [Guide](^docs/kache-strategy.md#install-the-local-schedule)

## Blocked Findings

None. Both findings have repairs within the specification. No author ruling or post-cycle decision is required.

## Recurrence

R5-F2 remains **partially fixed**, rather than being reopened after verification. The repair ledger explicitly claims a failed manager-environment read produces an unknown log; its test instead fails the unit-environment reader. The remaining site is the manager reader's error-to-empty conversion and the consumers listed above.

R6-F1 is a **new sibling** of review 5's R5-F2. The original shell-override cases are repaired. That repair added `manager_environment` but its fake emits raw values where the actual command emits escapes, and the cron branch assumes no inherited assignments. The earlier sweep should have covered those supported scheduler input forms before following their log identity into status and install output.

This does not require emulating arbitrary shell programs or introducing new configuration. The repair boundary is the scheduler's documented literal environment representation and an explicit unknown state for information that cannot be read. No other finding repeats a defect in this review.

## Input Robustness Matrix

The default for unreadable or invalid scheduler data is to retain the registration, show a located problem, and avoid treating unknown information as an empty valid value. A preview remains available beside that problem; install rejects an unreadable registration before changing it. Defined exceptions are empty command/action lists, which mean a registered job with nothing to start, and absent or empty runner environment values, which use the runner's documented fallback.

The existing strict JSON loaders and field validators remain intact. The Linux suite exercises genuine Cargo metadata plus absent, null, wrong-type, mixed-element, empty, duplicate-key, truncated and trailing-content cases through public target collection. Its scheduler cases exercise the shared D-Bus JSON loader, every command entry, environment entries, empty command lists and unloaded unit resets. Plist cases preserve missing versus empty arguments and reject duplicate/trailing content. The native suite exercises its corresponding Cargo metadata and task-action shape checks. No permissive filtering was introduced in the changed command-list code.

The new manager-environment loader is the exception: failure becomes `{}`, and supported escaped values are not decoded. The crontab loader also omits preceding environment assignments. Their affected field row is `SWEEP_LOG` / `XDG_STATE_HOME` / `HOME`, which share resolution: absent and empty values take the fallback; ordinary literal values work where collected; escaped manager values fail; crontab-wide values are ignored; a failed manager read is confused with valid absence. R5-F2 and R6-F1 inventory those failures and their clean sibling readers. These are string environment formats, so typed JSON null and collection-element shapes are not additional forms of an individual environment value. Neither repair needs a field-by-format Cartesian test matrix.

## Spec Coverage and Verification

| User-facing requirement | Strongest evidence reviewed | Assessment |
| --- | --- | --- |
| Worktree order, spaces, locked/detached worktrees, stale registrations, independent clones, explicit roots and Windows preflight | Level 1: real Git repositories and Cargo metadata in temporary fixtures on Linux and native Windows, with public-script argument recording. | Pass. |
| Shared and external targets, selected-user lists, nested target accounting, stale-target protection, hard links and one capacity projection | Level 1: temporary files, controlled capacity readings, real removal, both target orders and hard-link allocation checks. | Pass. |
| Target-volume cap selection after earlier passes, including unassessed input | Level 1: controlled volume and removal changes through preview and execution; APFS container controls. | Pass, including all R5-F5 instances. |
| Read-only preview, artifact age, fingerprint preservation, partial failure, active-build deferral and measured free-space change | Level 1: real temporary Cargo builds and filesystem checks, plus controlled race/error fixtures. | Pass. |
| Durable schedule anchor, install/remove/restore, next-run and real registered history | Level 1: public scheduler entry points with controlled responses; native suite also registers and removes a uniquely named temporary Windows task. | Anchor and lifecycle controls pass. History-source correctness remains open under R5-F2 and R6-F1. |
| Matched remote preview/execution against older fallback checkouts and host-group continuation | Level 1: shipped bundles, temporary fallback checkouts and controlled SSH; native PowerShell and cmd loader cases. | Pass. |
| Required live read-only inspection on build-linux | The implementation log's Phase 5 live-preview record and the earlier review's live scheduler inspection. | Existing evidence covers the acceptance check; this review ran no live cleanup or schedule changes. |

The specification contains no terminal encoder, keyboard, mouse or emulator-layout requirement needing Level 2 or Level 3. These command and filesystem behaviors are appropriately tested at Level 1. The changed implementation is shell, Python and PowerShell; no Rust API changed. The dedicated fixture drivers exercise it directly, so an unrelated Cargo test run would not add evidence for these findings.

| Verification performed for this review | Result |
| --- | --- |
| Linux: `python3 -B scripts/test-sweep.py --durations 8` | 146 passed in 13.901 s. Slowest test 0.925 s; no test reached 5 s. |
| Native Windows, isolated complete script bundle: `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File scripts/test-sweep-windows.ps1` | 50 passed, 0 failed. One existing directory-denial assertion skipped because the session bypasses its deny rule. Slowest case 3.02 s. Temporary staging was removed. |
| New manager/crontab reproductions | Public in-process install/status plus shipped wrapper and preview commands reproduce the findings. Actual registered cron commands were run with fixture-owned inherited environments and created their custom logs. All data and scheduler substitutes were temporary. |
| Bash syntax for the two runners, launcher, dispatcher, Cargo-path helper, installer helper and preflight | Passed. |
| Python syntax for the reporter, scheduler, scope module and fixture driver | Passed. |
| `git diff --check` | Passed. |

The declared remote hosts were `BUILD_WIN=build-win`, `BUILD_WSL=build-wsl`, and `BUILD_MACOS=bolt`; no `BUILD_LINUX` was declared. This review ran the local Linux and declared native Windows fixtures. The repair ledger records the WSL2 and macOS runs; cross-OS proof is left to the normal CI process and is not a readiness finding.

I corrected three stale behavior statements in the implementation log in place and added a dated verification note: ordered Windows actions are now compared, Unix age cleanup precedes toolchain inspection, and Windows output recording uses `Copy-SweepRunOutput`. Those record corrections are not findings. The spec is unchanged.

## Repair

> **started at:** 2026-12-02T08:54:37+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F2 | Linux schedule status can report the wrong log. Defect class: a scheduler input that could not be read is turned into a valid empty input before the job's log identity is chosen. | fixed | Every child row below is fixed or clean. Sweep of `sweep-schedule.py` and `sweep-report.py` for failed reads that become `{}`, `""`, or `[]` on the way to a log or registration decision: `manager_environment` (fixed), the unloaded-unit branch (R5-F2.11, fixed), `parse_cron_command`/`parse_unit` (environment stays `None`, so the log is unknown: clean), `read_crontab` (raises to `unreadable`: clean), `_show(service)` (the problem is recorded and does not feed the log: clean), `_bus_window` (`None` keeps the block as history: clean), `journal_outcome` (located history line: clean), launchd stdout path (clean), and `sweep-report.py` readers (they make no log decision: clean). |
| R5-F2.2 | A manager-environment read fails after the unit reads succeed → unavailable stays distinct from empty; the log is unknown with a located reason; the scheduler's result is kept | fixed | `manager_environment()` reads the Manager `Environment` D-Bus property through the shared strict `_bus_property` and `_environment_entries` validators and returns `UnreadableEnvironment(reason)` on any failure, never `{}`. `linux_log_path` resolves SWEEP_LOG, XDG_STATE_HOME, and HOME one at a time, as the runner's `${…:-…}` does, and reports the log unknown once it needs a name that only the unreadable environment could supply. `test_an_unreadable_manager_environment_leaves_the_systemd_log_unknown`: the control reads the manager's `custom.log` (deferred); after the failure, `log` is `None`, `last_result` is `success`, `last_logged` is `None`, there are no problems, and history holds exactly `the log path is unknown: could not read the systemd user manager's environment: … Access denied`. |
| R5-F2.8 | Preview and schedule-only descriptions, last-result reconciliation, history tail, install `Log:` → a known path or the explicit unknown state; no unrelated history | fixed | Same test: `describe` has no `Log` or `Last logged` row, `history_tails` is `[]`, `schedule("linux","status")` exits 0 with neither log path and no `--- last run`, and install exits 0 and prints `Log: unknown`. `test_the_linux_status_wrapper_names_an_unreadable_manager_environment` runs the shipped `linux-cargo-sweep.sh status` and `sweep.sh --status` against a stubbed `busctl` whose Manager property fails: exit 0, reason named, no tail, no `Log` row, no default path. |
| R5-F2.9 | Controls: a malformed unit `Environment` → unknown log; an explicit unit `SWEEP_LOG` with a failed manager read → correct log | clean | Same test: installing with `SWEEP_LOG=custom` while the manager read fails gives `Log: <custom>`, the deferred result, and empty history. A patched malformed `_bus_environment` still gives `None` with "the registered environment could not be read". Per-name subtests with the manager read failing: an empty unit `SWEEP_LOG` plus a unit `XDG_STATE_HOME` resolves; an empty `SWEEP_LOG` and `XDG_STATE_HOME` plus a unit `HOME` resolves; a unit `XDG_STATE_HOME` alone (the manager may set SWEEP_LOG) is unknown. |
| R5-F2.10 | Controls: denied crontab, launchd query, and native Task Scheduler query keep their error paths | clean | `test_an_unreadable_crontab_is_named_and_stops_every_change` and the launchd unreadable-query fixtures pass unchanged in the 156-test driver. No PowerShell file was changed in this cycle, so the native Windows reader is untouched; review 6 recorded its native run at 50 passed. |
| R5-F2.11 | Discovered sibling: the unloaded systemd unit branch resolved its log as if no manager environment existed even when a manager had answered | fixed | Decision: no user manager means nothing is inherited and the runner's defaults apply (missing ≠ unreadable); a manager that answered without a loaded timer is read through `manager_environment()`. `test_an_unloaded_unit_reads_its_log_from_an_answering_manager_only` covers three cases: the manager's SWEEP_LOG is used; a failed read is unknown with a history reason; with no manager the default is under HOME with no history. |
| R6-F1 | Inherited scheduler log settings are misread or ignored. Defect class: environment settings a scheduler legitimately passes its job are dropped or left undecoded before the history source is chosen. | fixed | Every child row is fixed or clean. Swept readers of scheduler environments on the path to a log, warning, or settings decision: the systemd manager (fixed, R6-F1.1), the crontab (fixed, R6-F1.2), the unit's JSON `Environment` and inline cron `env` (clean, R6-F1.5), launchd stdout and Windows `-LogPath` (clean, R6-F1.7), `_verify`/`policy_differences` (compare inline settings only, which install always writes: clean), `_cron_entries`/`_restored_differences` (rollback rewrites the whole snapshot, keeping crontab-wide lines: clean), and `_settings_details` (R6-F1.9). |
| R6-F1.1 | The systemd manager environment holds escaped `SWEEP_LOG`, `XDG_STATE_HOME`, or `HOME` containing spaces → the real path and its history | fixed | Followed the review's recommendation: status reads the structured D-Bus `as` property, so no shell decoder was added. The fake `show-environment` now emits `$'…'` as real systemctl does, so a text parser would fail. `test_manager_environment_values_with_spaces_name_the_systemd_log` has one subtest per name with `sweep logs/…` paths and checks the right `log`, the deferred `last_logged`, empty history, the tail header, and the install `Log:` line. Loader matrix in `test_the_manager_environment_reply_is_validated_before_it_names_the_log`: nonzero exit, invalid JSON, duplicate key, trailing data, wrong type, missing type, no data, non-array data, a non-string element, and an element without `=` each give an unknown log with one located history line; `data: []` is a known empty environment and the default under HOME applies. |
| R6-F1.2 | Crontab-wide `SWEEP_LOG`, `XDG_STATE_HOME`, or `HOME` before the managed row (with a `MAILTO` control) → inherited, with inline `env` overriding | fixed | New `cron_settings(lines, index)` follows cronie `load_env`: blank and `#` lines are ignored; a name can be quoted; blanks around `=` are allowed; a quoted value must close with the same quote, followed only by blanks; nothing is expanded; a setting applies to the rows below it. `inspect_cron` passes these settings as the inherited environment, and `entry.environment` stays the inline `env` only. `test_cron_status_reads_the_log_the_crontabs_own_settings_name` (one subtest per name, values with spaces, plus `MAILTO` and an unrelated job): install keeps the lines and prints `Log: <custom>`; status reads the custom log and never names the default. `test_cron_settings_reach_the_entry_as_cron_reads_them` covers a setting below the entry (ignored), a later override, blanks around `=`, single and double quotes, comments, schedule lines containing `=` (`30 2 * * * env …`, `@daily …`), and an unterminated quote. Reverting the one call site made 11 subtests fail. `RunnerOutputTests.test_a_cron_job_writes_the_log_status_resolves_from_its_crontab` runs the installed cron command through `/bin/sh` and the real runner with only cron's environment plus the crontab settings, and confirms the file written is the path status resolves. |
| R6-F1.3 | Status headline, warning decision, preview schedule section → result and warning taken from the custom log | fixed | `assert_status_reads` in the test above: the headline is `complete (…)` while the default log is deferred, and `describe` warn is `False`. `test_the_linux_status_wrapper_reads_the_cron_log_the_crontab_names` runs the shipped `linux-cargo-sweep.sh status` and `sweep.sh --status` with a stub crontab and no user manager: `Last result: complete …`, `Log` row, custom tail, and the default path absent. |
| R6-F1.4 | Registered-log detail, schedule-only tail, install confirmation → one resolved identity | fixed | The R6-F1.1 to R6-F1.3 tests check that install's `Log:` line, the `Log` detail row, and the `--- last run: … log <path> ---` header name the same path for both systemd and cron. |
| R6-F1.5 | Controls: unit JSON environment and inline cron `env SWEEP_LOG=…` with spaces keep precedence; no shell decoding of decoded JSON | clean | `test_cron_inline_settings_override_the_crontabs`: an inline `SWEEP_LOG=<home>/inline logs/job.log` wins over a crontab-wide `SWEEP_LOG` and over a crontab-wide `XDG_STATE_HOME`, in install and in status. Unit JSON values are used as decoded; the explicit-unit control is in R5-F2.9. |
| R6-F1.6 | Controls: defaults and empty values fall through like the runner's `${VAR:-fallback}`; missing ≠ unreadable | clean | Existing default-log tests pass. New cells: `SWEEP_LOG=` and `SWEEP_LOG=""` fall through to a crontab-wide `XDG_STATE_HOME`; `SWEEP_LOG=` alone gives `~/.local/state`; a legacy entry without a marker picks up a crontab-wide `XDG_STATE_HOME`. Missing versus unreadable is covered by R5-F2.11 and by `data: []` versus a failed read in R6-F1.1. |
| R6-F1.7 | Controls: launchd stdout path and native Windows `-LogPath` readers | clean | `test_launchd_status_without_a_stdout_path_never_reads_the_shells_log` and the launchd registered-path fixtures pass; neither reader was changed. No PowerShell change in this cycle. |
| R6-F1.8 | Sweep guide and resolver docstring → describe the inherited settings and the unknown-path fallback | fixed | The `linux_log_path`, `registered_log_run`, `manager_environment`, `_bus_property`, `Registration`, and `cron_settings` docstrings describe the new resolution; test comments saying "cron passes no XDG_STATE_HOME" were reworded. `docs/kache-strategy.md`, "Install the local schedule": the systemd job inherits the manager's environment, read from the structured `Environment` D-Bus property (the `show-environment` mention is gone); a cron job inherits the crontab's `NAME=value` lines above its entry, with inline `env` taking precedence, shown with an example crontab; a registered `SWEEP_LOG` always wins; an unreadable scheduler environment gives `History unavailable: the log path is unknown: <reason>` with no `Log` row and no tail. Status table rows were added for `Log` and that history line. `.claude/skills/os/linux.md` makes no claim about this, so it was left unchanged. |
| R6-F1.9 | Discovered sibling: crontab-wide `SWEEP_*` policy knobs and the `Settings … inherited from the scheduler: unknown` row | clean | Decision: crontab-wide knobs do not feed `_settings_details`. A generated entry always sets all seven knobs inline, so a crontab-wide knob never reaches it; `test_cron_inline_settings_override_the_crontabs` asserts a crontab-wide `SWEEP_TIME_DAYS=1` never appears in `describe`. Only a legacy entry without a marker inherits them, and install replaces it. The row is informational and drives no warning, verification, or rollback. Rejected alternatives: recording and showing inherited knob values (it would also need systemd manager values and new "set nowhere" wording: more surface for no reachable harm), and relabeling the row for cron only. |

### Outcome

**Complete.** Elapsed: about 12 minutes (08:54:37 to 09:06 UTC).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. Instance rows: 17 (10 fixed, 7 clean, including 2 discovered siblings). No finding or child row remains open.

| Verification | Result |
| --- | --- |
| `python3 -B scripts/test-sweep.py --durations 8` | Ran 156 tests in 14.822 s, OK. Slowest 0.928 s; none at or above 5 s. Load average 1.6. |
| `python3 -m py_compile` on `sweep-schedule.py`, `test-sweep.py`, `sweep-report.py`, `sweep_scope.py` | Passed |
| `bash -n` on the Linux and macOS runners, `sweep.sh`, `sweep-host.sh`, `cargo-path.sh`, `storage-preflight.sh` | Passed |
| `git diff --check` | Passed. Only the existing CRLF notices for `.ps1` files. |

No Rust or PowerShell code changed in this cycle, so `just test` and `just lint` have no affected Cargo package, and the Windows Task Scheduler reader is untouched. The changed Python is used only by the Linux and macOS adapters, and the driver exercises the launchd paths on this host. No `just cross-check` was run, because it targets Cargo packages; macOS and WSL2 proof is left to the normal CI process.
