---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/fixes/2026-11-01-fix-broken-sweep/spec.md"
plan: "fixes/2026-11-01-fix-broken-sweep/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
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
decisions-for-review:
    - |-
        A worktree that Git marks "prunable" is skipped only when its `.git` entry is confirmed absent. If that
        entry cannot be read, discovery stops with an error instead. The plan said to skip prunable records.
        Git also reports a live worktree as prunable when a permission problem hides its `.git`, so skipping
        every prunable record would silently drop a live checkout from both cleanup and protection. The
        alternative (always skip) is simpler but unsafe. Reversing it is a one-line change in
        `discover_worktrees` and `Get-SweepWorktrees` plus one test assertion.
    - |-
        A requested sweep directory that does not exist (or is not a directory) stops discovery with a located
        error before any cleanup. The old `sweep.sh` printed "skipping missing root" and continued with the
        others. The plan calls it "a located error" without saying whether the run continues. Stopping is the
        safer reading because a typo can otherwise turn into a sweep of only part of what was asked. To
        continue instead, `select_explicit` / `Get-SweepSelection` would record a skip and the explicit-root
        tests would change.
    - |-
        When the selected directory has no `Cargo.toml` of its own, discovery asks Cargo about the first
        manifest on each directory branch, as well as any manifest with a `target` entry beside it. The plan
        says to "inspect in-scope manifests" in that case but also not to probe unrelated fixture manifests.
        Probing only target-adjacent manifests would miss a workspace whose output is configured elsewhere;
        probing every manifest would hit deliberately broken fixtures. Changing the rule touches only the
        walk in `collect_targets` / `Get-SweepTargets`.
    - |-
        Phase 1 judged containment against the registered worktrees and selected roots it already knew about,
        plus the target's nearest enclosing checkout. The first review repair added a search inside present
        targets for independent checkouts holding Cargo output. The second repair extended the search
        to profile artifact subtrees. It still requires signs of Cargo output inside the independent
        checkout. The third review correction records what that condition misses.
    - |-
        On Windows, recursive project discovery skips directories whose names start with a dot, the same rule
        as Unix and as cargo-sweep, rather than directories carrying the Windows Hidden attribute. This keeps
        both platforms selecting the same projects from the same tree. Switching to the attribute would be a
        change to one condition in `Get-SweepTargets`.
    - |-
        Windows dry runs use Cargo Sweep's summary for disjoint targets. A target that contains or is contained by
        another selected target also uses `--verbose` so the preview can count overlapping candidates once.
        The Unix preview uses verbose output to measure the candidates' allocated blocks.
    - |-
        The Windows policy also sets `CARGO=<CargoPath>` for cargo-sweep, alongside the planned child-only
        `CARGO_TARGET_DIR`. cargo-sweep's own metadata call then uses the same Cargo as discovery, even when a
        scheduled task's PATH has no Cargo. To drop it, remove that one environment entry.
    - |-
        In the Windows preview, checkouts and target users are shown in their resolved Windows spelling
        (backslashes), while skipped worktrees keep Git's forward-slash spelling. Showing Git's spelling everywhere
        would change the policy output and the fixture assertions.
    - |-
        Until Phase 3 ships the matched-version bundle, remote `status` on native Windows runs the destination
        checkout's own `windows-sweep-preview.ps1`, as remote `run` already did. The old inline preview could not
        work once the preview loads its scope and policy modules from beside it. Phase 3's stdin bundle replaces
        this. A side effect until then: an older destination's preview now passes on cargo-sweep's exit code.
    - |-
        When the Windows build preflight is not inside a Git checkout, it skips automatic reclaim and says so.
        Sweeping every worktree instead would break the rule that the preflight reclaims only for its own
        checkout. The other option is to pass the launch directory as a non-Git explicit root.
    - |-
        Both previews gained new sections. Unix shows `Checkouts:`, targets with their users and estimates, skipped
        targets, and stale external targets with the reason each kept one was left in place. Windows shows
        `Checkouts:`, `Left in place:`, and per-target estimates with a "used by" line. Volume rows now cover only
        volumes that checkouts, targets, or stale candidates touch, labeled by mount point on Unix and by volume on
        Windows. The old Unix System and Home rows and the Windows every-PSDrive rows are gone. Restoring those rows
        touches only the drawing code and its tests.
    - |-
        On Windows, `run` checks for active builds once at the start and again before each present target, and
        does not retry. Windows has only the size-cap pass, run once per target. Unix keeps a check before every
        destructive pass and before its one directory-race retry.
    - |-
        When explicit roots are given, the Unix stale-target pass also asks Cargo for the output directories of
        the repository's other registered worktrees, so their configured targets stay protected as the plan
        requires. This costs a few extra `cargo metadata` calls. Without it, a test showed another worktree's
        configured target being offered as stale. If those outputs cannot be resolved, every stale candidate is
        kept and the run is marked incomplete.
    - |-
        If scope discovery reports any problem, the Unix stale-target pass is skipped (cleanup) or marked
        unassessed (preview). An unassessed checkout could configure an output that the pass would then fail to
        protect. The other option is to run the pass with partial protection. The rule is in
        `Preview.stale_targets` and `Run.stale_targets`.
    - |-
        A stale candidate left in place for a verified reason (inside or containing a checkout, overlapping
        a protected path) is listed but does not make the run incomplete. A fresh candidate is kept silently.
        An unreadable or uncertain safety check on a found candidate makes the run incomplete.
    - |-
        Unix cleanup runs cargo-sweep without `--verbose`, which keeps the scheduler log small. The engine checks
        the target path in each completion record, but not the individual removed paths, which only verbose mode
        prints. Preview does check every listed path. Switching cleanup to verbose output is one line in
        `cargo_invocation`, at the cost of a much longer log.
    - |-
        `SWEEP_MAX_SIZE` and `SWEEP_HARD_MAX_SIZE` accept Cargo Sweep's supported decimal and binary units
        and whole unitless values in MiB. An unsupported unit is rejected before cleanup or registration.
        The old shell passed any value through to cargo-sweep. The integer settings keep the old
        "must be a non-negative integer" message, and an empty value still means the default.
    - |-
        Two Unix simplifications. The incremental cap compares allocated size (`du` in cleanup, the shared size
        ledger in preview). The background thread that ran two preview scans in parallel is gone. When earlier
        passes already cover the size cap's overage, the cap share is 0, but the row is still labeled "(estimated
        share)".
    - |-
        The Linux runner now appends an `=== exit N ===` line to its log after each run, and cron status reports the last
        result from it. The plan said to read cron's last result "from the existing log", but that log had no result
        line. The alternative is to show "unknown" for cron. Undoing it touches `linux-cargo-sweep.sh`,
        `sweep-schedule.py::log_outcome`, and one assertion.
    - |-
        On macOS, when `SWEEP_LOG` is set at install time, launchd's stdout and stderr go to that path (and the value
        is registered in the job's environment). Otherwise the log stays at `~/Library/Logs/rusty-biscuit-sweep.log`.
        The plan only said to keep launchd's log paths. Always using the fixed path is a one-line change in
        `launchd_log_path`.
    - |-
        The new cron entry keeps the old marker comment text, so old and new marked entries are recognized by one
        rule. A new marker would also need the old one recognized for migration. Changing it touches the constant and
        its tests.
    - |-
        Unix scheduler paths with leading or trailing whitespace are refused as unrepresentable, along with control
        characters (the plan named only control characters). Allowing them is one check in `_representable` plus
        quoting work in the systemd writer.
    - |-
        Status shows only the registered `SWEEP_*` settings that differ from the manual invocation, plus one line
        listing the settings the registration leaves to the scheduler ("inherited, unknown"), and any registered
        `CARGO*`/`RUST*` variables. On Windows a cap equal to the manual one is hidden, a different one shows as
        "Cap N GB (manual M GB)", and a missing `-MaxSizeGB` shows "Cap unknown". Showing every setting instead only
        changes `_settings_details` and `Get-SweepScheduleSummary`.
    - |-
        The systemd service no longer has the `Documentation=file://…` line, because a checkout path with spaces
        cannot be written there safely. Restoring it needs a URL-encoded path in `systemd_units`.
    - |-
        On Windows, a failed task replacement attempts to restore the saved previous definition when the task
        is missing or its actions differ in launcher, arguments, or working directory. The current comparison
        includes additional actions in order, following the fifth review repair.
    - |-
        The Windows remote loader is a file, `scripts/windows-sweep-remote.ps1`, that `sweep-host.sh` encodes
        verbatim (comments included) into `-EncodedCommand`. That keeps it testable on Windows on its own. The plan
        described the loader without placing it. The encoded command is about 6,020 characters, leaving about 2,100
        under cmd.exe's limit, and `sweep-host.sh` refuses with exit 2 if it grows past the limit. Inlining it in
        `sweep-host.sh` would make the Windows fixture rebuild the command itself. The caller builds the Windows bundle
        with `python3`, so dispatching to a Windows host from Git Bash also needs `python3`.
    - |-
        Windows last-result codes: `0x41303` ("has not run yet") is hidden, `0x41301` is shown as "running", and any
        other nonzero code is shown in hex. Showing raw codes is a change to `Get-SweepScheduleSummary`.
    - |-
        A scheduler registration whose command list is present but empty is reported as registered with the
        blocker "no command is registered" (Windows: "No action is registered"), not as unreadable and not as
        "not installed". The plan states this for an empty action list. I applied it the same way to a systemd
        unit with no ExecStart and to a launch agent whose ProgramArguments is an empty array, although launchd
        itself would refuse to load the latter. The alternative is to treat the empty plist array as an invalid
        file ("could not be read"). Reversing it is one condition in `read_plist` plus one test cell.
    - |-
        On Windows, only Task Scheduler's "not found" answer now means "Not installed". Any other failure
        when reading the task (for example, access denied) makes the status preview's schedule line read
        "Unknown | Registration unreadable: <message>", and makes schedule-only status, install, and uninstall
        stop with that error. Before this change every failure silently read as "Not installed". The
        alternative, which keeps the old behavior, hides a real registration behind a permission problem.
        Reverting is the body of `Find-SweepTask` plus one fixture block.
    - |-
        The stale-target search keeps an unreadable directory in place and marks the preview incomplete
        when the directory could contain a Cargo marker within the configured search depth. The preview
        names the path and the failed read. Unreadable entries inside a candidate also leave it in place.
        See the fourth review correction below for the fixture evidence.
    - |-
        The sweep guide's "Run and inspect Cargo sweeps" section in `docs/kache-strategy.md` grew into seven
        task-oriented subsections (scope, targets, reading the preview, running, other machines, installing,
        repairing) inside the existing page, keeping its heading so existing links still work. The plan only
        said to update that guide. The alternative is a separate `docs/` page for sweep operation, linked from
        `kache-strategy.md` and `initialization.md`; that is cleaner for readers but moves an anchor that other
        documents link to. Redoing it is a move of that section plus link updates.
    - |-
        The guide tells a new machine to run `just sweep` or the private recipe `just _ensure-cargo-sweep` once,
        because the scheduled job and `scripts/sweep.sh` do not install cargo-sweep themselves. Naming a private
        (underscore) recipe in a guide exposes an internal entry point. The alternatives are to mention only
        `just sweep` (which also cleans), or to make the schedule installer install cargo-sweep. Changing the
        wording is one sentence; changing the installer is a code change in `scripts/sweep-schedule.py` and
        `scripts/windows-sweep-schedule.ps1`.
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

# Implementation Log for 2026-11-01-fix-broken-sweep (5 phases)

## Phase 1

### What landed

- `scripts/sweep_scope.py` (new, Python 3.9 standard library): `discover_worktrees`,
  `select_default` / `select_explicit` / `select_roots`, `collect_targets`, `revalidate`,
  `check_primary_anchor`, plus the public shape readers `parse_worktree_list` and
  `parse_cargo_metadata`. Discovery failures raise `ScopeError(location, code, detail)`;
  per-target problems are `Issue(location, code, detail)` records on `TargetScope.issues`.
  Records: `Checkout` (verbatim `path`, `resolved`, `(st_dev, st_ino)` identity, `origin`,
  Cargo `cwd`, discovery `scope`, owning `checkout`), `Target` (resolved `path`, Cargo's
  `configured` value, identity or None when absent, owning `manifest`, `owner`, ordered
  `users`), `TargetSkip` (`checkout-root`, `contains-checkout`, `unselected-checkout`).
- `scripts/windows-sweep-scope.ps1` (new, Windows PowerShell 5.1 + .NET): the same API and
  record semantics — `Get-SweepWorktrees`, `Get-SweepSelection`, `Get-SweepTargets`,
  `Test-SweepTarget`, `Assert-SweepPrimaryAnchor`, `ConvertFrom-SweepWorktreeList`,
  `ConvertFrom-SweepCargoMetadata` — with an `Add-Type` block for `CreateFileW` +
  `GetFinalPathNameByHandleW` + `GetFileInformationByHandleEx(FileIdInfo)` identity,
  `GetVolumePathNameW` + `GetDiskFreeSpaceExW` volume space (`Get-SweepVolumeSpace`, for
  Phase 2), `Invoke-SweepProcess` (explicit working directory, raw stdout bytes, concurrent
  stderr), and `ConvertTo-SweepArgument` (Windows argv quoting). JSON is read with
  `JsonReaderWriterFactory`, typed members, duplicate-key and trailing-content checks.
- Both modules carry the `# sweep-schedule-contract: 1` marker. The other contract files
  (`sweep.sh`, `sweep-report.py`, `cargo-path.sh`, the runners, the Windows policy/schedule
  modules) gain it in Phases 2–3 when they adopt the new behavior; adding it now would let a
  primary on this revision pass the anchor check while still running the old policy.
- Tests: `scripts/test-sweep.py` gained `WorktreeScopeTests`, `WorktreeListShapeTests`, and
  `CargoMetadataShapeTests` (10 tests). `scripts/test-sweep-windows.ps1` (new, created here
  rather than in Phase 4 so the Windows module has a fixture from day one; Phase 4 extends
  it) holds the 10 matching Windows cases.

### Requirement-to-test mapping

| Behavior (plan Phase 1) | Test(s) |
| --- | --- |
| Same root order, targets, and skips from primary, linked (path with spaces), and locked detached worktree; stale registration skipped; nested independent clone not entered; invalid fixture manifest never probed | `WorktreeScopeTests.test_every_live_worktree_selects_the_same_roots_and_targets`; Windows "every live worktree selects the same roots and targets" |
| Shared configured target recorded once with all users in first-owner order; owning manifest and Cargo cwd; `target` symlink / junction resolved to its physical directory | `test_a_shared_configured_target_is_one_target_with_every_user`; Windows "a shared configured target …" |
| Explicit roots: argument order, alias dedupe, subdirectory runs Cargo from the Git top level, non-Git root runs from itself, other worktrees protected; missing / non-directory root and default outside Git are located errors | `test_explicit_roots_change_only_the_selected_artifact_scope`; Windows "explicit roots …" |
| Target inside an unselected checkout or nested clone, equal to a checkout, or containing a known checkout is skipped with reason and users; absent external target eligible and marked absent | `test_targets_outside_the_selected_checkouts_are_skipped_and_named`; Windows "targets outside …" |
| Reused path → `foreign`; unreadable directory → `directory-unreadable` issue with other targets intact; permission-hidden worktree → `worktree-unreadable` abort; checkout deleted after discovery → `revalidate` `owner-missing` | `test_reused_deleted_and_denied_paths_have_located_outcomes`; Windows "reused, deleted, and denied …" (deny assertion skipped on build-win, see below) |
| Primary-anchor check: outdated primary named with retry instructions; current primary returned even when called from a linked worktree; bare primary → `primary-unusable`, never substituted | `test_schedules_anchor_only_to_a_current_primary_checkout`; Windows "schedules anchor only …" |
| Git porcelain shapes: verbatim values with spaces/newlines, unknown attributes kept; empty, unterminated, missing/empty/duplicate `worktree`, broken record boundary rejected | `WorktreeListShapeTests` (2); Windows "worktree list records …", "invalid worktree lists …" |
| Cargo metadata field shapes (genuine control, `packages: []` accepted; `target_directory` absent/null/number/empty/relative; `packages` absent/null/object; one invalid element; all-invalid element; null/empty/relative `manifest_path`) and document shapes (duplicate key, trailing content, truncated, non-object) | `CargoMetadataShapeTests` (2); Windows "cargo metadata shapes …" (adds a drive-less `\no-drive` case) |
| Windows argv quoting round trip (spaces, empty, quotes, trailing backslashes) | Windows "arguments survive Windows command-line parsing" |

Fidelity: F2 — real `git` and real `cargo metadata` against temporary repositories; the
metadata shape matrix injects Cargo's reply in-process (derived from a genuine result) so
the validator is exercised through the public `collect_targets` / `Get-SweepTargets` result.

### Runs

- Linux (local, Python 3.13.5): `python3 -B scripts/test-sweep.py` → 20 tests OK (10 new,
  10 existing) in 0.9 s.
- macOS (`bolt`, `/usr/bin/python3` 3.9.6, git 2.54): the three new classes → 10 tests OK.
  Staged with `tar` over `ssh -T -o BatchMode=yes` into a `mktemp -d` removed on exit.
- Native Windows (`build-win`, Windows PowerShell 5.1 via `powershell.exe -NoProfile
  -NonInteractive -ExecutionPolicy Bypass -File`, git 2.55.0.windows.3): 10 passed,
  0 failed, 1 assertion skipped, 14.9 s. Staged with `scp` to `%TEMP%\sweep-p1-*`, removed
  afterwards.
- Skipped assertion: the `directory-unreadable` check on Windows. The rig's elevated SSH
  session lists a directory despite an explicit `icacls /deny (RX)` ACE (backup privilege),
  so the fixture probes whether the deny is enforced and reports the assertion as skipped
  when it is not. The Unix equivalent runs and passes.

### Problems found and fixed during the phase

- Git reports a live worktree whose parent directory is unreadable as `prunable gitdir file
  points to non-existent location`. Skipping every prunable record would have silently
  dropped (and later failed to protect) a live worktree, so a prunable record is skipped
  only when its `.git` is confirmed absent; an unreadable one aborts discovery.
- Windows PowerShell 5.1 traps found on build-win: `@()` over an empty `List[object]` or an
  `OrderedDictionary.Values` throws "Argument types do not match"; `@(List) + @(List)`
  fails the same way; raw `FileSystemInfo` objects have no `PSIsContainer`; the .NET JSON
  reader silently ignores content after the first document (now checked by a C# scanner).
- On `bolt`, exec'ing a freshly written script over SSH stalls indefinitely (both under
  `$TMPDIR` and `$HOME`; `/bin/sh file` works). Recorded in `.claude/skills/os/macos.md`;
  the metadata tests inject Cargo's reply in-process instead of writing a fake `cargo`.

### Gates

- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs
  python3 scripts/ci/affected_scope.py`): `packages: [repo-deps, darkmatter]`,
  `change_class: package`. `repo-deps` is selected by the `scripts/` source change;
  `darkmatter` gets one narrowed L1 test-input cell because
  `shipped_schema_corpus::*::skills` reads `.claude/skills/` (the two `os` skill edits).
  Gates therefore ran; none were skipped.
- `just test repo-deps` (repo root): 921 run, 921 passed, 1 skipped; "921 test(s), none at
  or above 5.0s". Load average about 1.9 on this host.
- `just _lint repo-deps` (`cargo clippy -p repo-deps --all-targets -- -D warnings`): clean.
- `darkmatter`: `just test-slice 'test(/^shipped_schema_corpus::.*::skills$/)'`: 2 passed
  (rerun after the last skill edit, still green). One earlier attempt was refused with "does
  not run through _test_local_all" even though `just --show test` matches. That looks like
  the recipe's `grep -q` under `pipefail` racing with `just --show`. A plain rerun passed.
- `just check-tier-coverage`: the unrestricted run walks every area and hit my 10-minute
  timeout without a finding. `just check-tier-coverage scripts darkmatter` passed with
  0 stranded. The new tests are Python `unittest` and PowerShell fixture cases, not nextest
  tests, so tier markers do not apply to them.
- Dependent packages: none. No crate depends on these scripts, and `reverse_dependencies`
  is `[]`.
- Cross-OS: the new code carries OS-specific risk, so instead of `just cross-check` (which
  runs nextest for Rust packages and does not run these fixtures) it ran on macOS (`bolt`)
  and native Windows (`build-win`) as described under "Runs". WSL2 has not run it yet;
  Phase 5 covers that leg.

## Phase 2

Two forks did the work in parallel, and each owned its own files. One wrote the Unix policy. The other
wrote the Windows policy and the preflight wiring, and edited only the Windows case block of
`sweep-host.sh`. The orchestrator merged the results, checked them, and ran the gates.

### What landed

- **Unix engine.** `scripts/sweep-report.py` is now the one policy engine for preview and cleanup
  (Python 3.9, standard library only).
    - Interface: `[--dry-run] [ROOT ...]`, plus two internal options: `--install-tools` (used by
      `just sweep`) and `--status --schedule-summary TEXT`.
    - `scripts/sweep.sh` is now a launcher that runs `exec python3 -B sweep-report.py "$@"`. The
      `--preview-input` NUL protocol is gone from `sweep.sh`, the engine, `sweep-host.sh`, and the
      fixtures.
    - Scope comes from `sweep_scope.select_roots` and `collect_targets`. Each pass runs one nonrecursive
      `cargo sweep` per physical target:
        - the path argument is the manifest's directory
        - the working directory is the owner checkout
        - `CARGO_TARGET_DIR` is set for that child only
        - `RUSTUP_AUTO_INSTALL=0` always, and the preview also runs offline
    - Pass order: each owner's targets get the incremental, `--time`, and `--installed` passes; then
      that owner's targets get the size cap. The cap reads free space on the target's own volume
      (fresh in cleanup, projected in preview through the shared allocation ledger).
    - One stale-target pass runs at the end. It is protected against selected, registered, and
      configured outputs in both directions, and against Git boundaries.
    - Cleanup: the active-build guard runs before every mutation and before the one retry for a
      directory race. Each target is revalidated, and Cargo's completion records are checked. A
      failure exits nonzero, names the pass that may be partial, and lists the passes already done.
      Each volume's free space is read before its first mutation and once after the final action, and
      the observed change is printed, including zero.
    - Preview: an incomplete preview prints what it could verify and exits 1.
- `scripts/ensure-cargo-sweep.sh` is new and holds the old recipe body. `justfile::_ensure-cargo-sweep`
  now calls it. A local `just sweep` installs cargo-sweep only after discovery and the active-build check.
- **Windows.** `scripts/windows-sweep-policy.ps1` is new and holds `Invoke-SweepCargo`, `Get-SweepPlan`,
  `Invoke-SweepPreview`, `Invoke-SweepRun`, the active-build guard, and the schedule line.
    - `windows-cargo-sweep.ps1` now loads the scope and policy modules, adds an internal
      `-RepositoryAnchor`, and keeps all of its existing parameters. With no `-RepoRoot` it covers
      every worktree; with `-RepoRoot` it covers one explicit checkout.
    - `-DryRun` writes nothing and creates no log.
    - `windows-sweep-preview.ps1` now hands off to the policy's preview. The preview shows one capacity
      row per target volume, each target with its users, and an `Incomplete` row with a closing note
      naming the target and pass that could not be assessed.
- **Preflight.** `scripts/storage-preflight.sh` reads the build's Git top level (`git rev-parse
  --show-toplevel`) at launch, converts it with `cygpath -aw`, and passes it as `-RepoRoot` together
  with the existing `-MaxSizeGB`.
- **Contract markers** are now on `sweep.sh`, `sweep-report.py`, `cargo-path.sh`,
  `windows-cargo-sweep.ps1`, and `windows-sweep-policy.ps1`.
- **Interim remote paths in `sweep-host.sh`**, which Phase 3 replaces:
    - Unix embeds a base64 tar of the calling version's engine files and runs them from a scratch
      directory that it removes afterward. The exit code now reaches the caller; the old code always
      exited 0.
    - Windows `status` and `run` both run the destination checkout's own scripts.
- **Skills:**
    - `os/windows.md`: two PowerShell 5.1 traps. An `if` expression whose branch returns an empty array
      yields `$null`, and an `OrderedDictionary` with a `UInt64` key can bind to the integer indexer.
    - `os/macos.md`: over SSH on bolt, `diskutil` takes about 27 s per call, and the first run of
      freshly staged scripts is slow.

### Requirement-to-test mapping

| Behavior (plan Phase 2) | Test(s) |
| --- | --- |
| Exact Cargo argument vectors, working directory and `CARGO_TARGET_DIR`; nonrecursive; one call per pass per physical target when two worktrees share a configured target; users listed | `EngineTests.test_each_pass_runs_once_per_physical_target_from_its_owner`; Windows "preview and run share scope, order, and nonrecursive cargo-sweep calls", "a shared configured target is swept once for all its users" |
| Cap chosen from the target volume's free space, raised by an earlier owner's reclaim; cleanup reads free space fresh | `test_an_earlier_owner_reclaim_raises_a_later_target_to_the_roomy_cap` |
| Complete vs. incomplete capacity rows; an unassessed earlier pass forces the pressure cap; an unreadable input is named; incomplete preview exits nonzero | `test_unassessed_input_makes_the_affected_projection_incomplete`; Windows "a cargo-sweep error after a completed target fails the run as partial" (preview half) |
| A real temporary file is removed only by cleanup (preview leaves it, even with a build active); the observed volume change is printed | `test_incremental_caches_are_removed_by_execution_only`; Windows "preview and run share scope…" |
| Cargo-sweep exits 0 but logs `[ERROR]` or `[WARN] Failed to remove:` after a completed pass → nonzero, partial-run log | `test_a_failure_logged_with_a_zero_exit_stops_the_run_nonzero`; Windows "a cargo-sweep error after a completed target fails the run as partial" |
| A build that starts between passes defers with exit 0 and lists the applied passes | `test_a_build_starting_between_passes_defers_successfully`; Windows "a build starting between targets defers the run with its completed passes" |
| One retry only for a directory-not-empty race; a permission error fails; a build starting before the retry defers | `test_incremental_removal_retries_once_only_for_a_directory_race` |
| Stale targets: removed once; fresh, configured-target-overlapping, checkout-containing, and in-checkout candidates kept, also with explicit roots; preview leaves everything | `test_stale_external_targets_are_removed_once_and_protected_ones_kept` |
| Discovery error or invalid setting stops before any Cargo call | `LauncherTests.test_errors_stop_before_any_cleanup` |
| Proportional size-cap share; hard links credited only when the last link is selected; an estimated share never completes a link count | `test_a_cap_overage_already_covered_by_earlier_passes_is_an_estimated_share`, `test_blocks_are_counted_only_when_last_hardlink_is_selected`, `test_a_proportional_share_never_completes_a_hard_link_count` |
| Plain, bold, and color rendering; schedule section only with `--status` | `test_status_renders_the_schedule_in_plain_bold_and_color` |
| `all` continues after one host fails; the remote runs the shipped engine; staging is removed; exit codes propagate | `DispatcherTests.test_all_visits_local_and_unique_remotes_even_after_failure`, `test_engine_exit_status_reaches_the_caller_locally_and_remotely` |
| Windows `-RepoRoot` limits the run; dry run writes no log; the partial exit code survives output recording through `Copy-SweepRunOutput` | Windows "the public script limits -RepoRoot runs and writes no log for a dry run" |
| Windows status covers every worktree of its anchor and adds the schedule line | Windows "the status preview covers every worktree of its anchor and adds the schedule" |
| `storage-preflight.sh` passes `-RepoRoot` | `bash -n` only. A Windows Bash fixture run is in Phase 4's Windows fixtures task. |

Fidelity: F2. The tests use real Git and real `cargo metadata` against temporary repositories, with
cargo-sweep injected: in-process on Unix, and as a compiled fake `cargo-sweep.exe` on Windows. The
real-tool boundary was smoke-tested on Linux (see Runs).

### Runs

- `python3 -B scripts/test-sweep.py` (local Linux, Python 3.13): 32 tests OK in 2.3 s.
- `bash -n` OK for `sweep.sh`, `sweep-host.sh`, `ensure-cargo-sweep.sh`, `storage-preflight.sh`, and
  `cargo-path.sh`.
- Linux real-tool smoke test, using a temporary crate, cargo-sweep 0.8.0, and
  `SWEEP_INCREMENTAL_MAX_GIB=0`:
    - `sweep.sh --dry-run <crate>` exited 0, estimated about 32 KiB of incremental caches, and left
      them in place.
    - `sweep.sh <crate>` removed `target/debug/incremental`. The three Cargo passes reported "Cleaned
      nothing", and the run printed `[volume] /tmp: … (observed change +32.0 KiB)` and `Sweep complete.`
      before exiting 0.
- macOS (bolt, Python 3.9.6): 28 of the 32 tests passed. The 4 dispatcher tests were not run there,
  because they exec freshly written fake tools, which stalls over SSH on that host.
- Native Windows (build-win, Windows PowerShell 5.1, staged with scp into `%TEMP%\sweep-p2-*`):
  `test-sweep-windows.ps1` passed 16 and failed 0 in 32 s. One assertion was skipped: the deny-ACE
  check, which the elevated SSH session ignores (known from Phase 1). All changed `.ps1` files parse
  with the 5.1 parser. This is the cross-OS check for the Windows scripts; `just cross-check` does not
  cover `scripts/`.
- Gates, from the repository root, after all edits:
    - `just _lint repo-deps`: clean.
    - `just test repo-deps`: 921 passed, 1 skipped, no test at or above 5 s.
- The scope calculator also selected narrowed test-input cells, and both were run:
    - darkmatter, for `.claude/skills/os/*.md`: `just test-slice` with the
      `shipped_schema_corpus::…::skills` pair passed 2 of 2.
    - test-toolkit, for `justfile`: `just test test-toolkit` passed 591, skipped 4, none slow. The
      `tools` area has no `test-slice` recipe.
- Not run in this phase: a live preview against the real worktrees. Phase 5 does that once.
- An untracked `darkmatter/features/2026-11-30-log-entries/plan.md` appeared in the worktree during this
  phase. It was not created by this work and was left untouched.

## Phase 3

Two forks did the work in parallel, and each owned its own files. The Unix fork wrote the Unix schedules
and the Unix remote dispatch. The Windows fork wrote the Windows schedule and the Windows remote bundle, and
edited only the two Windows arms of `sweep-host.sh` and one new test class in `test-sweep.py`. The
orchestrator merged and reviewed the results, ran the gates, and updated the `os` skill.

### What landed

- **Unix schedules.** `scripts/sweep-schedule.py` is new: `sweep-schedule.py <linux|macos>
  <install|uninstall|status>`, Python 3.9 standard library only, with the contract marker.
    - Install calls `sweep_scope.check_primary_anchor` before any scheduler command. It then registers the
      primary checkout's runner and directory, with no root list. The registration carries the seven
      normalized `SWEEP_*` knobs, and `SWEEP_LOG` only when it was set.
    - systemd: unit files and a hand-made `timers.target.wants` link under `$XDG_DATA_HOME`. The timer is
      daily at 04:00 with `Persistent=true` and `RandomizedDelaySec=30m`. `WorkingDirectory=` is written
      literally with `%` doubled, and `ExecStart=:/bin/bash "<runner>" run` uses systemd escapes. The
      noninteractive linger messages are unchanged.
    - cron: the marker line is followed by `0 4 * * * cd '<dir>' && env K='v' … /bin/bash '<runner>' run`,
      with `%` escaped. The filter removes the exact old markerless signature and claims the line immediately
      after a marker only if it matches a supported sweep command.
    - Linux snapshots the unit files, link, crontab, and timer state before changing anything. It attempts
      to retire the other provider first and rolls back on reported replacement failures. A denied cron
      read stops replacement, and failed removal of the last managed line reaches rollback. A user-manager
      endpoint that does not answer blocks a migration to cron when installed unit files or a link are present.
    - launchd: the plist is staged beside the target and checked with `plutil -lint`. Install then boots out
      the old job, replaces the plist atomically, and bootstraps it in `gui/<uid>`, or `user/<uid>` when
      there is no GUI domain. A replacement failure triggers an attempt to restore the old plist and loaded
      state. Uninstall checks both domains. Review 2 reproduced a query or removal error that hid a live
      job. In the current fixtures an unreadable job remains unknown and an unsuccessful bootout reports
      the loaded job that survives. See the fourth review correction below for the remaining rollback gap.
    - Status reads the live registration:
        - systemd: `busctl --user --json=short get-property … ExecStart` for argv, `systemctl show` for the
          directory and timer state, and the journal when the manager has no exit timestamp
        - otherwise: the on-disk unit, the cron line (parsed, never evaluated), or `launchctl print` and
          then the plist
      It checks the runner and the directory separately and names the missing path as `Cannot start`. It
      shows legacy roots and registered settings that differ from the manual run, and marks unregistered
      settings as inherited and unknown.
- **Runners.** `linux-cargo-sweep.sh` and `macos-cargo-sweep.sh` carry the contract marker.
    - With no roots, `run` changes to its own checkout and runs `sweep.sh` with no arguments, so the policy
      discovers worktrees at run time. Linux keeps `run [ROOT ...]`, the log path, rotation and tail, and
      now logs `=== exit N ===` and exits with the sweep's status.
    - `install`, `uninstall`, and `status` hand off to `sweep-schedule.py`.
- **`sweep-report.py --status`** loads `sweep-schedule.py` lazily, only in status mode, and renders its
  records in plain, bold, and color. `--schedule-summary` and the bash `sweep_schedule` function are gone.
- **Windows schedule.** `scripts/windows-sweep-schedule.ps1` is new, with the contract marker. It holds
  `Install-SweepSchedule`, `Uninstall-SweepSchedule`, `Get-SweepScheduleState`, `Write-SweepScheduleStatus`,
  and `Get-SweepScheduleSummary` (moved from the policy module).
    - Install runs `Assert-SweepPrimaryAnchor` before any scheduler command, and keeps the task name,
      trigger, settings, principal, and description. The action is the primary's runner, quoted with
      Windows argv rules, run in the primary's directory as `-Operation run -RepositoryAnchor <primary>`
      with the cap and paths persisted and no `-RepoRoot`.
    - Before replacing, install exports the previous definition as XML. If the action that survives a failed
      registration differs from it, install restores it, then names what is registered now.
    - Status splits the action's arguments with `CommandLineToArgvW` and checks the runner and directory
      separately. It shows a legacy `-RepoRoot`, the cap compared with the manual one, next run, last result,
      and the last logged outcome from the registered log. A relative `-LogPath` is resolved against
      the task's working directory. If that directory is unknown, status reports unavailable history
      and keeps Task Scheduler's own result; see the eighth review correction below.
    - `windows-cargo-sweep.ps1` and `windows-sweep-preview.ps1` dot-source the module.
- **Remote dispatch** (`sweep-host.sh`). Both paths use `ssh -T` with `BatchMode=yes` from
  `cross-check-hosts.sh`.
    - Unix pipes a tar of `sweep.sh`, `sweep-report.py`, `sweep_scope.py`, `sweep-schedule.py`,
      `cargo-path.sh`, and `ensure-cargo-sweep.sh` into a fixed `bash -lc` loader whose arguments are
      single-quoted. The loader probes `$CODING_DIR/rusty-biscuit` and then `$CODING_DIR/<clone>` for
      `scripts/sweep.sh`, and stages the files in `mktemp -d`, which an EXIT trap removes. It runs
      `python3 -B sweep-report.py --install-tools|--status </dev/null` from the checkout and passes the exit
      code back.
    - Windows sends a Base64 UTF-8 JSON bundle (operation, style, clone, and the five PowerShell scripts) on
      stdin to `scripts/windows-sweep-remote.ps1`, passed as UTF-16LE `-EncodedCommand` (about 6,020
      characters; `sweep-host.sh` refuses at 8,191). The loader probes `CODING_DIR`, then the task's
      directory, then the clone. It writes only the known files to `$env:TEMP\rusty-biscuit-sweep-<guid>`,
      runs them with `-RepositoryAnchor`, and removes the staging directory in `finally`.
- **Skill:** `os/windows.md` gained three traps and facts: `Export-ScheduledTask | Out-String` appends a
  CRLF; a function defined in a test scope shadows a ScheduledTasks cmdlet; and `[Console]::In` receives
  piped stdin under both SSH shells.

### Requirement-to-test mapping

| Behavior (plan Phase 3) | Test(s) |
| --- | --- |
| Install from a linked worktree anchors to the primary. The registered action runs from its registered directory after the installing worktree is removed, and the next run includes a worktree added later | `ScheduleTests.test_a_schedule_installed_from_a_linked_worktree_follows_the_primary`; Windows "install from a linked worktree anchors a durable task at the primary" (real Task Scheduler, throwaway task name) |
| An outdated primary or an unrepresentable value is refused before any scheduler call | `test_an_outdated_primary_is_refused_before_any_scheduler_call`; Windows "install refuses an outdated primary before any scheduler command" |
| Broken legacy status: runner missing, directory present, `Result=success`, journal 203. The status is blocked with the runner named, and reinstall replaces it | `test_a_loaded_legacy_timer_with_a_missing_runner_is_blocked_then_replaced`; Windows "status reads a legacy -RepoRoot task and names its missing runner" |
| Cron migration in both directions with a changed checkout path; the unrelated entry is kept byte-for-byte; the old markerless line is removed; one schedule is left; a silent user manager blocks the change | `test_cron_migrates_in_both_directions_and_keeps_unrelated_entries` |
| A failed replacement rolls back and reports the surviving registration | `test_a_failed_replacement_restores_the_previous_registration` (systemd, launchd); Windows "a failed replacement restores the previous task and names what is registered" |
| Uninstall clears both Linux providers, and launchd from either domain | `test_uninstall_removes_both_providers_and_launchd_from_either_domain` |
| Spaces, `%`, quotes, and backslashes survive in systemd and cron; control characters are refused | `test_scheduler_encodings_keep_spaces_and_percent_and_refuse_control_characters` |
| A duplicate plist key, duplicate or wrongly shaped `busctl` JSON, and a journal result that differs from the manager's are reported rather than trusted | `test_registration_inputs_with_invalid_shapes_are_reported_not_trusted` |
| Linger message when an administrator is required | `test_linux_install_keeps_the_timer_when_linger_requires_admin` |
| Unix SSH fallback parity: an older destination checkout with only `scripts/sweep.sh` runs the shipped engine; `CODING_DIR` with a space; staging removed on success and failure; `-T` passed | `DispatcherTests.test_a_fallback_checkout_without_the_new_scripts_runs_the_shipped_engine`, plus the updated `test_all_visits_…` and `test_engine_exit_status_…` |
| Windows bundle: the five files byte-identical, with operation, style, and clone; the command is under 8,191 characters; exit codes propagate | `WindowsDispatchTests.test_run_and_status_ship_the_calling_scripts_and_settings`, `test_the_remote_exit_status_reaches_the_caller` |
| The Windows loader runs through PowerShell and `cmd.exe` against an older fallback checkout with a space in `CODING_DIR`; the shipped policy previews and runs; staging is removed after success and after failure | Windows "the remote loader runs the shipped policy on an older checkout through PowerShell and cmd" |
| `--status` rendering in plain, bold, and color; not-installed still exits 0; `--schedule-summary` is rejected | `EngineTests.test_status_renders_the_schedule_in_plain_bold_and_color` |

Fidelity: F2. The tests use real Git and real `cargo metadata` in temporary repositories, and stub the
scheduler tools (`systemctl`, `busctl`, `journalctl`, `crontab`, `launchctl`, `plutil`, `loginctl`) as PATH
fakes. On Windows the fixture uses the real Task Scheduler under a throwaway task name, and stubs cmdlets
for the failure cases. `ssh` is a PATH fake on the Unix side; on Windows the loader runs under real
`powershell.exe` and `cmd.exe` with stdin piped in.

### Runs

- `python3 -B scripts/test-sweep.py` (local Linux): 43 tests OK in 3.0 s.
- `bash -n` OK for `sweep-host.sh`, `linux-cargo-sweep.sh`, `macos-cargo-sweep.sh`, and `sweep.sh`. The
  three Python files compile under Python 3.9.6 on bolt (Unix fork).
- Read-only check against this host's real registration (Unix fork): status reports the legacy timer as
  loaded with last result `exit status 203/EXEC` from the journal, even though systemd says
  `Result=success`. It names the missing runner and directory separately, shows the frozen root, and marks
  the seven settings as unknown. Nothing was changed.
- Real output shapes observed:
    - `busctl --json=short` gives `{"type":"a(sasbttttuii)","data":[[path,[argv…],…]]}`.
    - The journal records the failure only as `EXIT_STATUS:"203"`, followed by `UNIT_RESULT:"exit-code"`.
    - On bolt, `launchctl print` nests blocks; the parser was checked against a real job there.
- Native Windows (build-win, Windows PowerShell 5.1, staged with scp into `%TEMP%\sweep-p3-*`):
  `test-sweep-windows.ps1` passed 21 and failed 0. One assertion was skipped: the deny-ACE check, which the
  elevated SSH session ignores. All `.ps1` files parse with the 5.1 parser.
- A real read-only `bash scripts/sweep-host.sh status build-win` exited 0.
    - It fell back to the cross-check clone `B:\coding\build-linux--feat-fix-sequence\rusty-biscuit`.
    - It reported the real task as `Ready | Next … | Runner missing: C:\Users\ken\rusty-biscuit\scripts\windows-cargo-sweep.ps1 | Directory missing: C:\Users\ken\rusty-biscuit | Legacy root … | Last result 0x8007010B`.
    - No staging directory was left behind, and the real task was untouched.
- Gates, from the repository root after all edits:
    - `just _lint repo-deps`: clean.
    - `just test repo-deps`: 921 passed, 1 skipped, none at or above 5 s.
- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py`): packages `repo-deps`, `darkmatter`, `darkmatter-cli`, `test-toolkit`;
  `change_class` `package`. The working tree also holds Phase 2's uncommitted changes. This phase's
  test-input change is `.claude/skills/os/windows.md`, which selects darkmatter's narrowed
  `shipped_schema_corpus::…::skills` cell. `test-toolkit` and `darkmatter-cli` come from Phase 2's `justfile`
  and skill edits, which Phase 2 already ran.
- Darkmatter narrowed cell: `just test-slice` refuses in the darkmatter area ("does not run through
  _test_local_all"), and `just test -E '…'` breaks on just's argument quoting. It was run as `cargo nextest run
  -p darkmatter --features effects-instrumentation,work-counters -E 'test(/shipped_schema_corpus::.*::skills$/)'`,
  the same features `just test` uses for the library: 2 passed, 0 failed.
- Not run in this phase:
    - a real systemd or launchd install. Phase 5 used controlled scheduler responses and read-only
      inspection of the existing live Linux registration
    - `just cross-check`, which does not cover `scripts/`; build-win was exercised directly instead
    - the Python `ScheduleTests` on bolt (the earlier stall of freshly written fake tools over SSH)

## Phase 4

- Started 2026-12-02. Baseline: `python3 -B scripts/test-sweep.py` ran 43 tests in 2.9 s, all passing.
- Gap analysis against the plan's Phase 4 list: the existing suites already covered the Git porcelain matrix,
  the Cargo metadata matrix on both platforms, worktree order and launch-directory scope, shared configured
  targets, threshold crossing, APFS pools, failure/deferral logs, cron/systemd migration, failed replacement,
  the legacy missing runner, and both Windows SSH loaders. The work below fills the remaining cells.

### Defects found and fixed

- `sweep-schedule.py` `read_plist`: a malformed or trailing-garbage plist raised `ExpatError`, which is not a
  `ValueError`, so `inspect_launchd` did not catch it and `status` would have crashed. It now becomes a located
  "not well-formed" problem on a registration that still reads as installed.
- `sweep-schedule.py` `_bus_argv`/`_bus_environment`: the busctl reply's `type` was never checked; a non-array
  `data`, a non-string or empty executable path, and an `Environment` entry without `=` were not rejected. Each
  now names the field (`ExecStart.type`, `ExecStart.data[0].path`, `ExecStart.data[0].argv`,
  `Environment.data[1]`).
- An empty command list (systemd `ExecStart` data `[]`, plist `ProgramArguments: []`, Windows `Actions` empty)
  retains the registration and reports "no command is registered" or "No action is registered".
  A null Windows action list retains the registration and reports `Action unknown: Actions is null`.
- `windows-sweep-schedule.ps1`: `Get-ScheduledTask -ErrorAction SilentlyContinue` turned any query failure into
  "Not installed". `Find-SweepTask` now treats only `ObjectNotFound` as absent; the preview summary shows
  "Unknown | Registration unreadable: …", and the other operations stop with the error.
- `read_plist` also rejects non-string `EnvironmentVariables` values (previously copied through).

### Requirement → test mapping (all new unless noted)

| Plan requirement | Test |
| --- | --- |
| Registered nested worktree; symlink alias as launch directory | `WorktreeScopeTests.test_a_worktree_registered_inside_the_primary_and_a_symlinked_launch_keep_one_scope` |
| Configured target through an alias into an unselected checkout | added cell in `test_targets_outside_the_selected_checkouts_are_skipped_and_named` |
| Identical scope, Cargo cwd/arguments and byte estimates from three launch directories; preview writes nothing; one aggregate for a direct multi-root preview | `EngineTests.test_the_preview_is_the_same_from_every_launch_directory_and_changes_nothing` |
| Cross-volume output: own cap, own projection row, own observed delta | `EngineTests.test_a_target_on_another_volume_gets_its_own_cap_projection_and_delta` (stat device remapped in-process) |
| Multiply linked file spanning targets | `EngineTests.test_a_file_linked_into_two_targets_is_counted_once_and_only_when_both_go` |
| Checkout removed after discovery during a run | `EngineTests.test_a_checkout_removed_after_discovery_is_left_alone_and_reported` |
| Orphan depth boundary above/below; overlap in both directions with configured targets, including with an explicit scope; uncertainty in the safety scan | `EngineTests.test_stale_targets_respect_the_depth_boundary_overlaps_and_uncertainty` |
| systemd D-Bus `ExecStart`/`Environment` field and document shapes; empty list distinct from no registration | `ScheduleTests.test_systemd_replies_with_invalid_shapes_are_reported_not_trusted` (replaces the old two-cell test) |
| launchd plist `ProgramArguments`/`WorkingDirectory`/`EnvironmentVariables` shapes, duplicate key, trailing/truncated XML; empty array, loaded and unloaded | `ScheduleTests.test_launch_agent_files_with_invalid_shapes_are_reported_not_trusted` |
| Read-only live inspection; stored settings vs manual environment (systemd and launchd) | `ScheduleTests.test_status_reads_the_registration_without_changing_it` |
| `storage-preflight.sh -RepoRoot` from Windows Bash: low/recovered/failed/skipped/disabled/invalid, recorded native arguments | `PreflightTests` (3 tests, stub tools) and Windows case "storage preflight from Git Bash reclaims only the building checkout with native arguments" (real Git Bash, real `cygpath`, a native recorder exe) |
| Windows Task Scheduler action shapes; empty action list; query failure is not "not installed" | Windows case "task actions with missing or empty fields read as registered with a named blocker" |
| Windows preview writes nothing | snapshot assertion added to "preview and run share scope, order, and nonrecursive cargo-sweep calls" |
| Suite dispatcher names its adapter; Windows propagates the PowerShell exit | `test-sweep.py` `__main__` (verified on build-win via `py -3 -B scripts/test-sweep.py`) |

Already covered before this phase (kept unchanged): Git porcelain matrix, Cargo metadata matrix on both
platforms, threshold crossing, APFS pools, failure/deferral logs, cron/systemd migration with an unrelated row,
`%` and spaces in unit paths, outdated primary, failed replacement and restore, legacy missing runner,
Unix `all`/fallback through stub SSH, both Windows SSH loaders, scheduled action after worktree removal/addition.

Mutation checks: disabling each fix (ExpatError catch, empty-argv blocker) and each engine rule (revalidate,
hard-link count, per-device pools, orphan overlap in both directions, uncertain safety scan) made the matching
new test fail. The candidate-contains-protected direction is enforced twice (path prefix and identity
ancestry); the test fails only when both are removed.

Smell search over the readers: `journal_outcome` still skips undecodable journal lines (an optional runtime
observation, shown as "none recorded" when nothing usable remains); `EnvironmentVariables` absent → `{}` is the
launchd format's meaning. Both left as they are.

### Runs

- Local Linux: `python3 -B scripts/test-sweep.py`: 54 tests, OK, 4.1 s (adapter line printed). `bash -n` clean
  for `sweep.sh`, `sweep-host.sh`, `linux-cargo-sweep.sh`, `macos-cargo-sweep.sh`, `ensure-cargo-sweep.sh`,
  `storage-preflight.sh`.
- WSL2 (`build-wsl`, Linux 6.18 WSL2, Python 3.14.4, staged with `tar` over `ssh -T -o BatchMode=yes` into a
  `mktemp -d` removed on exit): 54 tests OK in 9.6 s.
- macOS (`bolt`, 27.2.1, Python 3.12.5): the full suite hangs because exec'ing a freshly written stub over SSH
  stalls (known host trap; re-checked that clearing extended attributes does not help, recorded in
  `.claude/skills/os/macos.md`). The 34 tests that do not exec stubs (`EstimateTests WorktreeScopeTests
  WorktreeListShapeTests CargoMetadataShapeTests EngineTests LauncherTests`) passed in 18.8 s. Stalled stub
  processes and three hung runs from my earlier attempts were killed on bolt.
- Native Windows (`build-win`, Windows PowerShell 5.1, Python via `py -3`): all `.ps1` files parse with the 5.1
  AST parser; `py -3 -B scripts/test-sweep.py` → "native Windows adapter", 23 passed, 0 failed, 1 assertion
  skipped (deny ACE bypassed by the elevated session, as before), 56 s, exit 0. The first run failed two of my
  new assertions (a `[string]` parameter turned `$null` into `""`; NTFS reported fixture directories' write
  times lazily, so the no-write snapshot now compares directories by presence and files by size and time).
- Incident: a first staging attempt lost its directory name (PowerShell quoting through the SSH shell, then
  zsh `echo` turning `\U` into an escape), so `scp` wrote the nine staged files to `C:\scripts\` and then to
  `C:\`. Both were confirmed by write time to be mine and removed, and `C:\scripts` was created by that copy
  and removed. The staging directory under `%TEMP%` was removed at the end.
- Scope calculator (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py`): `packages: [repo-deps, darkmatter]`, `change_class: package`; gates ran.
- `just _lint repo-deps`: clean. `just test repo-deps` (after the last edit): 921 passed, 1 skipped,
  "921 test(s), none at or above 5.0s". Load average about 5 on 16 cores.
- darkmatter narrowed cell for the `.claude/skills/os/macos.md` edit: `cargo nextest run -p darkmatter
  --features effects-instrumentation,work-counters -E 'test(/shipped_schema_corpus::.*::skills$/)'`: 2 passed.
- No `just cross-check`: it does not cover `scripts/`; build-win and build-wsl were exercised directly.

## Phase 5

Phase 5 has no code changes. It updates the guides and skills, runs the fixtures on all four environments, proves the real Cargo tool boundary on Linux, and takes one read-only live status on `build-linux`. Phase 4's changes are still uncommitted in this tree, so the gate scope below covers them too.

### Native Linux fixture (build-linux)

- Host: `build-linux`, Linux 7.0.14-30-pve x86_64, Python 3.13.5, cargo 1.98.1, cargo-sweep 0.8.0.
- `python3 -B scripts/test-sweep.py` from the worktree root: 54 tests, OK, 4.3 s; printed `sweep fixtures: Unix adapter (linux, Python 3.13.5)`.
- `bash -n` on `scripts/sweep.sh`, `sweep-host.sh`, `linux-cargo-sweep.sh`, `macos-cargo-sweep.sh`, `ensure-cargo-sweep.sh`, `storage-preflight.sh`: all parse.

### Rust tool boundary (build-linux, real cargo-sweep 0.8.0)

- Workspace: `mktemp -d /tmp/sweep-proof.XXXXXX`, a Git repo with a fixture-only identity, a dependency-free binary crate; `cargo generate-lockfile --offline`, then `RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_INCREMENTAL=1 cargo build --offline --locked`. `target/debug/incremental` held 120 KiB.
- Settings: `SWEEP_INCREMENTAL_MAX_GIB=0`, `SWEEP_ORPHAN_DIRS=<fixture>/cache` (empty, fixture-only).
- `bash scripts/sweep.sh --dry-run <fixture>/ws`: exit 0. Listed the explicit checkout, its target at `~120.0 KiB`, one `/tmp` volume row, `Incremental caches ~120.0 KiB` expected, other passes under "No savings expected". The incremental directory was still 120 KiB afterwards.
- The first `bash scripts/sweep.sh <fixture>/ws` printed `Sweep deferred because build processes are active.` / `No passes were applied.` and exited 0: another session on this host was compiling at that moment (`pgrep -x 'cargo|rustc|…'` was empty a few seconds later). This is the shipped deferral, observed for real.
- The retry exited 0: `[incremental] … removing incremental caches`, then the removed-toolchains, 14-day, and `[capacity] 172.8 GiB free >= 100.0 GiB floor … applying unconditional cap` / 200 GB cap passes, each on `<fixture>/ws/target` with `[INFO] Cleaned nothing` from cargo-sweep; `[volume] /tmp: 172.8 GiB free before, 172.8 GiB after (observed change +120.0 KiB)`; `Passes applied:` listing all four passes with the target and checkout; `Sweep complete.` `target/debug/incremental` no longer existed. The fixture directory was removed.

### Live read-only status (build-linux)

- `just sweep-status` from `/home/build/wt/rusty-biscuit/feat-fix-sequence`, run once (91 s, almost all of it the allocated-size survey of 254 GiB of candidates), exit 0. No cleanup, install, or registration refresh.
- Checkouts, in Git's order: `/home/build/coding/rusty-biscuit (primary)`, `/home/build/wt/rusty-biscuit/feat-fix-sequence (linked)`, `/home/build/wt/rusty-biscuit/fix-schema-cache (linked)` (branch `fix/schema-cache`).
- Targets: primary `target` ~0.0 B; `feat-fix-sequence/target` ~211.8 GiB; `fix-schema-cache/target` ~42.7 GiB; each worktree's `darkmatter/dmls/zed-dmls/target` ~0.0 B (a separate Cargo workspace inside the checkout); each listed with its user.
- One volume row for the shared ZFS volume: `/  450.0 GiB total, 416.8 GiB used, 33.2 GiB free now, ~287.6 GiB free after`. Expected: incremental ~215.2 GiB, older than 14 days ~81.0 KiB, 200 GB cap (estimated share) ~39.2 GiB; total ~254.4 GiB. No incomplete input was reported.
- Schedule section: `Systemd timer loaded | Next Wed 2026-12-02 04:26:00 UTC | Last result: failed with exit status 203/EXEC`, with `Cannot start: runner missing: /home/build/wt/rusty-biscuit/fix-biscuit-terminal/scripts/linux-cargo-sweep.sh` and `Cannot start: working directory missing: /home/build/wt/rusty-biscuit/fix-biscuit-terminal`, the registered root, and the settings line listing every `SWEEP_*` variable as inherited from the scheduler (unknown).
- Read-only comparison: `systemctl --user show rusty-biscuit-sweep.service` gives the same `ExecStart` path and `WorkingDirectory`; the timer's `NextElapseUSecRealtime=Wed 2026-12-02 04:26:00 UTC` matches. The unit journal's last entry (Dec 01 04:21:57) is `Failed at step EXEC … No such file` / `status=203/EXEC`, matching the displayed last result. `systemctl show` itself reports `Result=success` / `ExecMainStatus=0` for the inactive service, so the journal, which status reads, is the authoritative last result.
- The legacy registration was left as it is; repairing it (`just install-sweep` from an updated primary checkout) is the author's call.
- Cosmetic: the `Cargo size cap (200 GB) (estimated share)` label is wider than the reclaim column, so its value is pushed right of the others. Not changed in this phase.

### WSL2 fixture (build-wsl)

- Host: Ubuntu 26.04 LTS on WSL2 (kernel 6.18.33.2-microsoft-standard-WSL2), Python 3.14.4, GNU bash 5.3.9.
- Staged the 19 sweep files under `scripts/` (`test-sweep.py`, `test-sweep-windows.ps1`, `sweep.sh`, `sweep-host.sh`, `sweep-report.py`, `sweep-schedule.py`, `sweep_scope.py`, `linux-cargo-sweep.sh`, `macos-cargo-sweep.sh`, `ensure-cargo-sweep.sh`, `storage-preflight.sh`, `cargo-path.sh`, `cross-check-hosts.sh`, and the seven `windows-*.ps1`) with a `tar` pipe into `mktemp -d /tmp/sweep-test.XXXXXX`. Nothing else was needed on any host.
- `timeout 600 ssh -T -o BatchMode=yes -o ConnectTimeout=15 build-wsl "bash -lc 'cd /tmp/sweep-test.4DcL94 && python3 -B scripts/test-sweep.py'"`: 54 tests, OK, 11.4 s; `sweep fixtures: Unix adapter (linux, Python 3.14.4)`. `bash -n` passed on all eight staged `.sh` files. Scratch removed.

### macOS fixture (bolt): partial, rig-limited

- Host: macOS 27.2.1 (26B131), `/usr/bin/python3` 3.9.6, `/bin/bash` 3.2.57 (arm64).
- Full suite, `timeout 300 ssh … bolt "cd '$B' && python3 -B scripts/test-sweep.py -v"`: killed at 5 min. It stalled at the first `DispatcherTests` case that runs a stub tool by path (the known bolt exec stall); `test_all_visits_local_and_unique_remotes_even_after_failure` printed FAIL before the run was killed, which is consistent with its stubs stalling (its traceback is printed only at the end of a run, so it was not captured). The same test passes on Linux, WSL2, and through the Windows dispatch.
- Subset, `timeout 300 ssh … bolt "cd '$B' && python3 -B scripts/test-sweep.py EstimateTests WorktreeScopeTests WorktreeListShapeTests CargoMetadataShapeTests EngineTests LauncherTests"`: 34 tests, OK, 17.4 s; `sweep fixtures: Unix adapter (darwin, Python 3.9.6)`.
- Not run on macOS: the 20 tests in `DispatcherTests`, `WindowsDispatchTests`, `ScheduleTests`, and `PreflightTests` (dispatch, launchd install/status through stub `launchctl`, preflight). Their launchd logic runs on Linux against controlled `launchctl`/`plutil` stubs. Re-probing found the stall applies to any non-system script run by path over SSH, not only fresh files; `.claude/skills/os/macos.md` now says so. Making these classes runnable on bolt means invoking every stub through its interpreter in the test code, which was out of scope for an evidence task.
- Cleanup: stalled stub processes killed (`kill -9`), the staging directory and the run's leftover fixture directory removed. Left alone: four `$TMPDIR/tmp*` fixture directories and a `wedge.sh` process that predate this run. The probe wrote and then removed `/tmp/p1` and `/tmp/p2` on bolt without checking first that they were unused.

### Native Windows fixture (build-win)

- Host: Windows 11 Pro 10.0.26300.0, Windows PowerShell 5.1.26100.9818, Python 3.13.14 via `py -3`. Commands were sent as `powershell -NoProfile -NonInteractive -EncodedCommand`; files staged with `scp -B` into `%TEMP%\sweep-<guid>\scripts` (target checked nonempty first; `C:\scripts` absent afterwards).
- PowerShell 5.1 AST parse (`[System.Management.Automation.Language.Parser]::ParseFile`) of all seven `.ps1` files: no errors.
- `py -3 -B scripts\test-sweep.py` from the staging dir: `sweep fixtures: native Windows adapter (scripts/test-sweep-windows.ps1)`, `windows-sweep: 23 passed, 0 failed, 1 assertion(s) skipped` (`unreadable directory: this session bypasses the deny ACE`, as in Phase 4), exit 0, 74 s. Scratch removed; no leftover processes.

### Guides and skills

- `docs/kache-strategy.md`: "Run and inspect Cargo sweeps" rewritten around tasks (command table; which checkouts are covered, with explicit Unix roots, Windows `-RepoRoot`/`-MaxSizeGB`, and the preflight; which targets, including shared and external ones and the unselected-checkout skip; reading the preview, estimated versus observed space, and the schedule lines; running a sweep; sweeping another machine with the per-OS fallback order and the matched script bundle; installing the schedule with cadence, logs, and the primary-checkout contract; a new repair section). Two Mermaid diagrams (install → run-time discovery, repair). The "Sweep script" pass list, the stale-target pass (no longer "orphan by construction"), the native Windows policy, the other-hosts schedule bullets, and "Files and backups" now match the scripts. Historical measurements are kept. The heading anchor `#run-and-inspect-cargo-sweeps` is unchanged.
- `docs/initialization.md`: the sweep paragraph covers every worktree, the four passes, per-volume caps (80 GB on Windows), and install from any worktree anchoring in the primary.
- Skills: `rust-devops/SKILL.md` and `os/build-hosts.md` sweep summaries (worktree scope, explicit roots, the caller's scripts on remote hosts, primary-checkout anchoring, corrected fallback order, standing clones outside the scan); `kache/SKILL.md` item 4 (cap depends on the target's own volume; 80 GB on native Windows); `os/macos.md` (wider exec stall, cleanup pattern, runnable subset).
- The Unix fallback is `$CODING_DIR/rusty-biscuit` then the cross-check clone, while Windows also tries the installed task's working directory between them. The systemd timer has `RandomizedDelaySec=30m`. Windows checks for `cargo, rustc, clippy-driver, link, lld-link` and Unix for `cargo|rustc|clippy-driver|cargo-nextest`. On both platforms, a deferral exits 1 if the run has already recorded an assessment issue and exits 0 otherwise.
- Left as found: three older references to other fixes in unrelated sections of `docs/kache-strategy.md` (lines 4, 10, 73), which break the "docs never name a fix" rule but predate and fall outside this change.

### Completion audit

Spec acceptance criteria against evidence (Unix fixture `scripts/test-sweep.py`, Windows fixture `scripts/test-sweep-windows.ps1`):

| Criterion | Evidence |
| --- | --- |
| Same root order, targets, and estimate from three launch directories; spaces, locked, stale registration, nested clone; scoped explicit and preflight calls | `WorktreeScopeTests.test_every_live_worktree_selects_the_same_roots_and_targets`, `…a_worktree_registered_inside_the_primary_and_a_symlinked_launch_keep_one_scope`, `…explicit_roots_change_only_the_selected_artifact_scope`, `EngineTests.test_the_preview_is_the_same_from_every_launch_directory_and_changes_nothing`, `PreflightTests.test_a_low_volume_reclaims_only_the_building_checkout_with_native_arguments`; Windows "every live worktree selects the same roots and targets", "the public script limits -RepoRoot runs…", "storage preflight from Git Bash reclaims only the building checkout…" |
| External shared target included once with its users; target inside an unselected checkout skipped and reported | `…a_shared_configured_target_is_one_target_with_every_user`, `EngineTests.test_each_pass_runs_once_per_physical_target_from_its_owner`, `…targets_outside_the_selected_checkouts_are_skipped_and_named`; Windows "a shared configured target is swept once for all its users", "targets outside the selected checkouts are skipped and named" |
| One capacity row per volume, threshold crossing from an earlier root, other-volume cap, overlap and hard links once, unreadable input incomplete | `EstimateTests.test_apfs_volumes_with_the_same_capacity_share_a_row`, `…blocks_are_counted_only_when_last_hardlink_is_selected`, `EngineTests.test_an_earlier_owner_reclaim_raises_a_later_target_to_the_roomy_cap`, `…a_target_on_another_volume_gets_its_own_cap_projection_and_delta`, `…a_file_linked_into_two_targets_is_counted_once_and_only_when_both_go`, `…unassessed_input_makes_the_affected_projection_incomplete`; live status shows one `/` row for three checkouts |
| Stale-target pass reclaims once and protects checkouts, targets, overlaps | `EngineTests.test_stale_external_targets_are_removed_once_and_protected_ones_kept`, `…stale_targets_respect_the_depth_boundary_overlaps_and_uncertainty` |
| Schedule survives installer removal, picks up new worktrees, names missing runner, replaces legacy, cron migration | `ScheduleTests.test_a_schedule_installed_from_a_linked_worktree_follows_the_primary`, `…a_loaded_legacy_timer_with_a_missing_runner_is_blocked_then_replaced`, `…cron_migrates_in_both_directions_and_keeps_unrelated_entries`, `…a_failed_replacement_restores_the_previous_registration`; Windows "install from a linked worktree anchors a durable task at the primary", "status reads a legacy -RepoRoot task and names its missing runner"; live status names the missing runner and directory on build-linux |
| Preview preserves paths, sizes and modification times in the fixture, build between passes, partial failure, host-group failure, older fallback checkout | `…the_preview_is_the_same…_and_changes_nothing` uses a stub sweeper and does not observe inode-change time. See the second review correction below for the live fingerprint write. Other cases are `…a_build_starting_between_passes_defers_successfully`, `…a_failure_logged_with_a_zero_exit_stops_the_run_nonzero`, `DispatcherTests.test_all_visits_local_and_unique_remotes_even_after_failure`, `…a_fallback_checkout_without_the_new_scripts_runs_the_shipped_engine`; Windows "a cargo-sweep error after a completed target fails the run as partial", "a build starting between targets defers…", "the remote loader runs the shipped policy on an older checkout through PowerShell and cmd" |
| Platform entry points on Linux, WSL2, macOS, native Windows | Linux 54/54, WSL2 54/54, Windows 23/23 (1 known skip), macOS 34/54 (rig stall, see above) |
| Live read-only preview on build-linux | Recorded above: both linked targets, one shared `/` projection, real schedule state |
| Actual cleanup and before/after report with temporary data | Rust tool boundary proof above |

- Quoting round trips: `ScheduleTests.test_scheduler_encodings_keep_spaces_and_percent_and_refuse_control_characters` and Windows "arguments survive Windows command-line parsing"; shipped SSH files: `WindowsDispatchTests.test_run_and_status_ship_the_calling_scripts_and_settings` and the 19 files staged above. `git diff --check`: clean (only Git's LF→CRLF notices for the two `.ps1` files).
- Gates: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` → `packages: [repo-deps, darkmatter]`, `change_class: package` (repo-deps from Phase 4's uncommitted scripts; darkmatter is a narrowed test-input cell for the `.claude/skills` edits), so the gates ran. `just test repo-deps`: 921 passed, 1 skipped, none at or above 5 s. `just _lint repo-deps`: clean. darkmatter narrowed cell, `just test-slice 'test(/^current_root_migration_guard::/) | test(/shipped_schema_corpus::.*::skills$/)'` from `darkmatter/`, after the last skill edit: 6 passed. No other package depends on `repo-deps`'s scripts.
- At the Phase 5 close, the 20 remaining Unix cases lacked macOS results after the exec stall. Review 3 observed three dispatcher failures on bolt. After that repair, Review 4 ran all 115 current cases on bolt successfully.
- Live operational state, unchanged by this work: the build-linux systemd timer still points at the deleted `fix-biscuit-terminal` worktree and fails with `203/EXEC`; the build-win task is still the legacy registration. Repair, per the guide: update the primary checkout, run `just install-sweep` on that machine, then `just sweep-status`.

### 2026-12-02 review corrections

- The cap entry described a GB-style requirement. A temporary crate queried with the installed
  cargo-sweep 0.8.0 and the sweep settings loader confirmed that bare values, decimal sizes,
  and binary units are accepted. The loader also accepts an unknown unit which the real tool rejects.
- The scheduler entry overstated preservation and rollback. In the shipped scheduler fixture,
  a failed cron read or final deletion left the old job alongside the newly installed timer.
  An orphaned management marker followed by a backup command caused that command to be removed.
- The Phase 3 verification note predicted a live Unix install in Phase 5. The Phase 5 run
  inventory records controlled scheduler fixtures and read-only live inspection instead.
- In Review 1, the outcomes entry generalized the Unix deferral result to Windows. At that point
  the native run loop returned 0 even after its assessment found an issue. The repair changed that
  path. The current behavior is recorded in the second review correction below.
- The Phase 1 test mapping overstated containment coverage. The existing fixture checks a target
  containing a registered worktree. A temporary target containing an independent checkout was
  admitted on Linux and on native Windows.
- The stale-candidate note said fresh candidates were listed. A new Cargo-marked directory in
  the temporary stale-cache fixture remained on disk and was absent from both preview and cleanup
  output.

### 2026-12-02 second review corrections

- The earlier containment entry described a classifier with no search inside targets. Current
  Linux and Windows fixtures skip a directly nested independent checkout with build output.
  A temporary real Cargo target on Linux and the native detector on build-win also showed
  that a checkout within a profile's `build` subtree was missed at that point. Review 2
  recorded that boundary as R2-F1. The second repair extended the search into the subtree.
- The Phase 3 cron entry described pre-repair behavior. Current scheduler fixtures preserve
  an unrelated line after an orphaned marker, reject denied reads, and report a failed removal.
  A separate launchd probe refused both query and removal of a loaded agent. Uninstall removed
  the plist, returned 0 and left the agent loaded. The systemd fixture reproduced the same
  loss of live state when the user-manager endpoint stopped answering. Review 2 records
  both cases as R2-F2.
- The Phase 5 outcomes entry still described the pre-repair Windows deferral. The current
  native suite's absent-target case removes a worktree after discovery, then triggers a build
  deferral. It reports the checkout loss and returns 1. A deferral with an assessment issue
  already recorded behaves the same way on Unix and Windows.
- The acceptance audit treated the stubbed preview case as proof of a read-only preview.
  It verifies that the fixture's file entries, sizes and modification times stay the same.
  In a separate temporary Cargo build with cargo-sweep 0.8.0, a real preview restored the
  aged fingerprint file's access time and advanced its inode-change time. Review 2 records
  the live metadata write as R2-F5.
- The native Windows suite's pass count reports assertion outcomes. A timing repeat on
  build-win measured the durable scheduled-task case at 12.385 s in the suite and 12.811 s
  alone, and the remote-loader case at 7.038 s in the suite and 7.153 s alone. Both exceed
  the five-second Level 1 budget. Review 2 records the timing failures as R2-F6 and R2-F7.

### 2026-12-02 third review corrections

- The containment entry described the first repair's profile-subtree exclusion as current.
  The Linux and native Windows scope fixtures now enter those subtrees and skip a checkout
  with its own build output there. The remaining condition looks for output inside the
  nested checkout. A real Cargo build-script fixture with an independent checkout and
  an external build target exposed the remaining source-deletion path.
- The size-cap entry said the loader accepts unsupported units. The current Linux
  settings, execution and scheduler fixtures reject them before any cleanup or registration
  and accept the valid decimal, binary and unitless controls.
- The Phase 5 audit still described the macOS dispatcher cases as unrun. The current test
  files ran to completion on bolt with Python 3.12.5. The 88-case set passed. Of the other
  nine cases, six passed and three dispatcher tests failed. The shipped quoting changed the
  loader on Apple Bash 3.2.57. Running the quote function directly reproduced the corruption.
  A scratch copy with portable quoting and canonical fixture paths passed all four dispatcher tests.
- The second review correction describes the live fingerprint metadata write observed in
  that review. In the current Linux real-Cargo fixture, preview made no timestamp writes
  and preserved each fingerprint file's access, modification and inode-change times before
  cleanup removed the aged artifacts. The native suite also now passes the previously slow
  schedule and loader cases within the five-second limit, including with an ambient process
  named `cargo.exe`.

### 2026-12-02 fourth review corrections

- The stale-search decision above said unreadable branches were skipped without making the estimate
  incomplete. The current Linux fixture sets directory and marker permissions, then checks that preview
  exits 1, names each refused read, and keeps the affected paths. Both targeted stale-target cases passed.
- The Phase 3 entry still described the earlier hidden launchd job. The current scheduler fixtures passed
  for a denied query and a refused bootout, keeping the registration unknown or visible as appropriate.
  A separate rollback probe loaded an `80GB` cap, changed the backing plist to `8GB` without reloading,
  and refused the replacement bootstrap. Recovery loaded `8GB` from that file. The remaining difference
  concerns the policy of the surviving job and is recorded in Review 4 under R2-F2.
- The Phase 5 macOS stall and the Review 3 dispatcher failures describe earlier runs. Review 4 shipped
  the current scripts to bolt and ran `python3 test-sweep.py` under Python 3.12.5. All 115 cases passed
  in 51.5 s, including the dispatcher, schedule and preflight cases.

### 2026-12-02 fifth review corrections

- The Windows preview decision said all targets use only Cargo Sweep's summary. The native
  nested-target fixture on build-win verified the arguments sent to Cargo Sweep. Both nested
  targets received `--verbose` and the disjoint control did not.
- The Windows rollback decision described the surviving action comparison without its limit.
  A temporary Task Scheduler fixture on build-win returned the original first action plus a
  second sweep action. The comparison kept the changed task when replacement failed. After
  the rollback wrote the saved definition, the same changed read-back was reported as restored.
- The Phase 4 result grouped null Windows actions with an empty collection. The current native
  action-shape fixture on build-win verified that both retain the registration and that null
  produces `Action unknown: Actions is null` while the empty array reports no action.

### 2026-12-02 sixth review corrections

- The Windows rollback decision still said additional actions were omitted. The current native
  fixture suite passed both additional-action install and restoration cases on build-win;
  `Get-SweepActionKey` and `Get-SweepActionDifference` now include the later actions. The decision
  above is corrected to describe the current implementation.
- The Phase 2 pass-order entry still put the toolchain pass before the age pass. The current
  `drive` implementation runs incremental, age, then toolchain, followed by the cap. The Linux
  fixture `test_each_pass_runs_once_per_physical_target_from_its_owner` and the real aged-artifact
  cleanup case both passed. The entry above now records that order.
- The Phase 2 Windows test mapping still named `Tee-Object` as the output recorder. The current
  runner uses `Copy-SweepRunOutput`; the native explicit-root partial-failure and refused-log-write
  cases passed. The mapping now names the current recorder.

### 2026-12-02 seventh review correction

- The Phase 3 Windows status entry claimed that history always came from the registered job's log.
  That holds for an absolute `-LogPath`. A native PowerShell probe on build-win supplied an action
  whose working directory was a temporary primary checkout and whose `-LogPath` was
  `logs\sweep.log`. With status running from a different temporary checkout, both
  `Get-SweepScheduleSummary` and `Write-SweepScheduleStatus` read that checkout's deferred log
  instead of the primary's completed log. Changing only the action's log argument to the absolute
  primary path made both readers report the completed log. The entry above is corrected in place.
  The production-code defect is tracked separately in review 7; this record correction adds no finding.

### 2026-12-02 eighth review correction

- The Phase 3 Windows status entry still described the relative-log defect reproduced in review 7.
  That statement is now false following its repair. Review 8 reran the current native Windows
  fixture suite on build-win: 52 cases passed, none failed, with the existing deny-ACE assertion
  skipped. The relative-log case put completed history under the task's working directory and
  misleading deferred history under the inspecting checkout. Both status forms read the completed
  history; the absolute-path control also passed. With no working directory, both readers reported
  the unknown history location and retained Task Scheduler's result. The relative-log installation
  case confirmed registration under the primary checkout. The entry above now describes that
  verified behavior. The seventh review correction remains a record of the earlier reproduction.
