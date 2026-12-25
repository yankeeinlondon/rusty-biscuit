---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: "2026-12-02T09:33:59+00:00"
spec: 2026-11-01-fix-broken-sweep/spec.md
implemented: false
description: "A **fix** review of `2026-11-01-fix-broken-sweep/spec.md`"
fix: 2026-11-01-fix-broken-sweep/review-8.md
previous: 2026-11-01-fix-broken-sweep/review-7.md
---

# Review 8 · Fix broken Cargo sweep

The fix is **production ready**. R7-F1 is verified fixed across all twelve required instances. No new findings, partial repairs, or newly discovered siblings remain. No author decision is needed.

## Previous Finding Verification

I read [review 7](./review-7.md) before assessing the repair and checked each child in its finding ledger against the implementation and executable fixtures. I also checked the finding inventories and verification tables in reviews 1–6. Their earlier findings were closed by subsequent verification; none remains separately open. None of the seven earlier reviews contains a `## Human rulings` section.

The implementation is the repository's Python, Bash, and PowerShell sweep tooling. No Rust implementation changed in this repair. The tests below exercise its public inspection functions, shipped entry points, actual temporary Git/Cargo repositories, and controlled scheduler responses.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R7-F1 — Relative registered log paths are read from the inspecting checkout | R7-F1.1–R7-F1.12, individually checked below | **verified fixed** | The Unix suite passes all 162 tests; the native Windows suite passes all 52 cases. Source inspection confirms that history consumers receive an absolute job log or an explained unknown location. | None. |
| R7-F1.1 — Loaded Linux unit history | Relative `SWEEP_LOG`, `XDG_STATE_HOME`, and `HOME` | **verified fixed** | The systemd fixture independently changes each variable while status runs from a linked worktree containing misleading history. All three resolve to the primary's completed log. A real Linux runner replay creates its relative log in the primary. | None. |
| R7-F1.2 — Inherited manager history | The same three variables; loaded and unloaded units | **verified fixed** | The manager branches of the systemd relative-log test resolve the primary path in both states. An unloaded unit reads no run history. | None. |
| R7-F1.3 — Inline cron history | Each of the three variables set inline; actual log present and absent | **verified fixed** | The cron fixture reports the primary's completed run. Removing that log leaves no recorded result, despite the misleading log in the inspecting checkout. | None. |
| R7-F1.4 — Crontab-wide history | Each of the three inherited settings, with inline-precedence controls | **verified fixed** | The cron relative-log and assignment-order tests pass. Inherited values are combined with inline overrides before anchoring. A quoted value with leading whitespace remains relative and is anchored accordingly. | None. |
| R7-F1.5 — On-disk and legacy Linux registrations | Unloaded unit; explicit legacy roots with a registered directory; unknown legacy directory | **verified fixed** | The unloaded-unit branches display the primary's absolute path. The legacy fixture reads the log in its distinct registered directory. The legacy cron case without a directory reports unknown history and reads no substitute. | None. |
| R7-F1.6 — Outcome classification and warnings | Completion versus misleading deferral; bracketed and older unbracketed history | **verified fixed** | Relative-log fixtures assert the completed result and headline. The launchd fixture also checks unbracketed history. Inspection of the shared history reader, reconciliation, and description confirms the resolved file supplies the result and warning decision. | None. |
| R7-F1.7 — Unix public status and preview | Wrapper, preview schedule section, details, tails, and install confirmation | **verified fixed** | The shipped Linux wrapper and `sweep.sh --status` run from a linked worktree and show the primary's completed result and absolute log path. The tail is attributed to that file. Relative-install fixtures verify the confirmation path. | None. |
| R7-F1.8 — Loaded launchd history | Relative stdout with registered working directory; missing directory; older log format | **verified fixed** | The launchd relative-output fixture passes through public inspection. Both log formats use the primary's file. Without a working directory, history becomes unknown and launchd's own successful result remains. | None. |
| R7-F1.9 — Native Windows history | Relative and absolute task arguments; unknown directory; drive-relative and UNC controls; both status forms | **verified fixed** | On build-win, the relative-log case passes in 0.10 s. It changes both PowerShell's location and the process directory to a checkout holding misleading history; summary and detailed status still read the task's completed log. Unknown-directory controls preserve Task Scheduler's result and print no tail. | None. |
| R7-F1.10 — Default and unknown-source controls | Defaults, absolute paths, spaces, failed reads, missing launchd stdout, unloaded plist | **verified fixed** | Existing Unix and native Windows controls pass. Absolute paths return unchanged; unresolved sources stay unknown. The shared readers do not replace them with a path from the inspecting process. | None. |
| R7-F1.11 — Registration comparisons and dispatch | Install verification, rollback, policy comparison, remote dispatch | **verified fixed** | Both suites pass rejection and restoration cases, including additional commands/actions and changed policy. Normalization happens before writing and verifying a new registration; existing Windows argument comparisons retain the registered spelling. Remote fallback and loader cases pass. | None. |
| R7-F1.12 — Installation directory preparation | Relative Unix and Windows logs installed from a linked worktree | **verified fixed** | Unix installation tests confirm launchd creates the primary's log parent, and its stdout, stderr, environment, and confirmation name the same absolute file. Systemd and cron read-back pass. The native relative-log install case passes in 0.78 s and registers the primary path. | None. |

The relevant production paths are the repository's [Unix history resolution](scripts/sweep-schedule.py#L265), [Unix history consumers](scripts/sweep-schedule.py#L301), [launchd inspection](scripts/sweep-schedule.py#L1012), and [Windows task history resolution](scripts/windows-sweep-schedule.ps1#L67). The [sweep guide](docs/kache-strategy.md#run-and-inspect-cargo-sweeps) now explains relative paths and unknown execution directories consistently with these paths.

## Unblocked Findings

None.

## Blocked Findings

None. The repaired behavior stays within the specification and needs no new decision.

## Recurrence

There is no recurring open finding in this review. R7-F1 closed the relative-path siblings of R5-F2 and R6-F1; the earlier failed-read and inherited-environment cases still pass. The earlier cleanup-scope, allocation, timestamp, scheduler-restoration, output-failure, and test-duration findings retain their executable controls. No newly found sibling is being counted as a successful repair.

## Input Robustness Matrix

The repair changes how an already validated path obtains its execution directory. It adds no file format or configuration field. I checked the existing loaders and their public-result tests rather than adding a second matrix for each log consumer.

The default for invalid structured scheduler input is a located diagnostic that retains the registration and withholds information that cannot be established. A failed read is not an empty registration. Cargo metadata errors yield located scope issues and no admitted target for that metadata. The exceptions are defined empty command lists, known empty environments, and absent or empty runner settings taking their documented fallback.

| Shared validator or loader | Shapes and public evidence | Assessment |
| --- | --- | --- |
| Cargo metadata JSON | Genuine Cargo control; absent, null, wrong type, empty or relative target path; invalid package/member shapes; duplicate keys, trailing content, truncation, and non-object document. The Unix public target collector and native metadata cases pass. An empty package list remains explicitly supported. | Pass. |
| systemd JSON and command/environment validators | Fixtures cover absent data, null, wrong whole-field types, mixed and wholly invalid elements, empty collections, duplicate keys, truncation and trailing content. Invalid commands remain visible as unknown commands; invalid required environment data leaves history unknown. | Pass. |
| Manager environment through public scheduler inspection | I additionally checked seven cases in-process: valid control, absent data, null, numeric data, one invalid element beside a valid element, every element invalid, and an empty array. All invalid cases keep the loaded registration and report the manager source; the control and empty case select the documented default. | Pass. |
| Launch agent plist | Public inspection tests cover a real plist control, absent arguments, wrong collection and element types, empty arguments, wrong directory/environment types, duplicate keys, malformed XML and trailing XML. Registration and its diagnostic remain visible. Plist has no null value shape. | Pass. |
| Native task action collection | Native cases exercise absent, null, wrong collection/element types, mixed valid/invalid actions, empty actions and repeated named arguments. Invalid data does not become an absent task or silently discard later actions. | Pass. |
| Relative log strings after validation | Every Linux log-setting source, launchd stdout and native task argument is checked under its job base. Absolute/default controls pass. Missing execution bases withhold relative history rather than borrowing the inspecting checkout. | Pass. |

I also checked permissive-default patterns in these readers. The manager preserves read failures as `UnreadableEnvironment`; environment arrays validate every element before constructing their dictionary; path anchoring preserves unknown sources. No new silent filtering or empty fallback was introduced by this repair.

## Spec Coverage and Verification

| User-facing requirement | Strongest applicable verification reviewed | Assessment |
| --- | --- | --- |
| Default primary-first live-worktree selection, spaces, locked/detached entries, stale registrations, nested clone boundaries and explicit scope | Level 1: temporary Git repositories in both suites; same-launch-directory preview controls; actual Windows preflight argument recorder. | Pass. |
| Configured external targets, shared users, physical deduplication and unselected-checkout protection | Level 1: both suites inspect and execute temporary targets, including shared external outputs and independent clones under removable build output. | Pass. |
| One projection per volume, overlap and hard-link accounting, target-volume threshold and incomplete estimates | Level 1: Unix controlled volume/APFS responses, threshold-crossing and hard-link cases; native nested-target accounting and actual removal controls. | Pass. |
| Bounded, aged stale-cache cleanup with checkout and target protection | Level 1: Unix temporary marked caches, overlap, scope and unreadable-input cases; actual fixture deletion. | Pass. |
| Read-only preview, artifact age and pass order | Level 1: real Cargo fixtures check live fingerprint metadata and aged-artifact removal; both platform suites verify policy calls and preview state. | Pass. |
| Build deferral before destructive work, partial failure, output/log failure and observed capacity changes | Level 1: controlled process/build transitions, shipped runners, real filesystem fixtures, refused output sinks and native locked-log cases. Tests assert outcomes and completed passes. | Pass. |
| Durable schedule anchor, future worktrees, legacy replacement, migration and failed-replacement recovery | Level 1: temporary registered-command replay and controlled scheduler lifecycle tests; native temporary task round trip and later-action/rollback comparisons. | Pass. |
| Actual registration, startup blockers, schedule settings, latest result and correctly sourced history | Level 1: public inspection and shipped status/preview controls, including every R7-F1 instance above and unavailable-history cases. | Pass. |
| Host selection, failure continuation and caller-version fallback on an older remote checkout | Level 1: Unix dispatcher fixtures; native PowerShell and cmd loader executions with exit and staging-cleanup assertions. Earlier macOS dispatcher evidence is retained in review 4. | Pass. |
| One read-only preview on build-linux showing the affected worktrees and real schedule state | The implementation log's Phase 5 records the live invocation, both linked targets, one shared-volume projection, and independent registration/journal comparison. Earlier reviews checked this evidence. | Covered by the existing acceptance record; no production cleanup or schedule repair was needed for this review. |

These are command, scheduler, and filesystem requirements. The specification makes no keyboard encoding, keybinding, mouse, or terminal-emulator rendering promise requiring Level 2 or Level 3. The dedicated script drivers are the relevant checks; a Rust package rebuild would not provide additional evidence for this repair.

| Review check | Result |
| --- | --- |
| `python3 -B scripts/test-sweep.py --durations 15` | 162 passed in 15.341 s; slowest 0.940 s. No test reached 5 s. |
| `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File scripts/test-sweep-windows.ps1` on declared `BUILD_WIN=build-win` | 52 passed, 0 failed; slowest 3.05 s. One existing deny-ACE assertion skipped because the account bypasses that restriction. Every top-level script was staged in a unique temporary directory and staging was removed. |
| Additional public manager-environment shape checks | Seven cases passed in-process against the current scheduler implementation. |
| Bash syntax for the dispatcher, both runners, sweep launcher, Cargo-path helper, tool installer and preflight | Passed. |
| Python syntax for scheduler, reporter, scope and fixture driver, parsed with Python 3.9 grammar | Passed. |
| `git diff --check` | Passed, with Git's existing PowerShell line-ending notices. |

`BUILD_MACOS=bolt` and `BUILD_WSL=build-wsl` were also declared; no `BUILD_LINUX` was declared. This review does not claim a new macOS or WSL2 execution. Cross-OS release evidence remains CI's responsibility; its absence is not an open finding.

## Implementation Record Correction

The implementation log's Phase 3 entry still said that Windows relative history was read from the inspecting checkout. The current native run disproved that statement. I corrected it in place and added a dated eighth-review note describing the completed-log, misleading-log, unknown-directory and installation checks. The seventh-review note remains the historical record of the earlier defect. This correction is not a finding or a human-review item.

The spec and its frontmatter were left unchanged. Review 7's `next` link now points here; its `implemented`, `implemented-by`, and claimed finding result remain unchanged. Implementation is complete and ready for review; the fix directory remains active.
