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
        "A target that contains a checkout" is judged against the checkouts discovery knows about (every live
        registered worktree of each represented repository, and every selected root, including a non-Git
        explicit root), plus the target's own nearest enclosing checkout. Discovery does not scan the inside
        of a target for unrelated nested Git checkouts. Scanning a 200+ GiB target tree on every run would be
        slow, and Cargo output does not normally hold Git checkouts. If reviewers want that scan, it belongs
        in the target classification step of both scope modules, bounded by depth.
    - |-
        On Windows, recursive project discovery skips directories whose names start with a dot, the same rule
        as Unix and as cargo-sweep, rather than directories carrying the Windows Hidden attribute. This keeps
        both platforms selecting the same projects from the same tree. Switching to the attribute would be a
        change to one condition in `Get-SweepTargets`.
    - |-
        Windows dry runs call cargo-sweep with `--dry-run` only, not `--verbose`. The `[INFO] Would clean:` line
        is all the Windows estimate uses, and verbose output lists every candidate file. The Unix preview does use
        `--verbose`, because it measures each candidate's allocated blocks itself. Adding verbose output on Windows
        is one argument in `Invoke-SweepCargo`.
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
        A stale candidate left in place for a verified reason (still fresh, inside or containing a checkout,
        overlapping a protected path) is listed but does not make the run incomplete. Only an unreadable or
        uncertain safety check does. Otherwise a cache directory that holds a clone would fail every scheduled
        run.
    - |-
        Unix cleanup runs cargo-sweep without `--verbose`, which keeps the scheduler log small. The engine checks
        the target path in each completion record, but not the individual removed paths, which only verbose mode
        prints. Preview does check every listed path. Switching cleanup to verbose output is one line in
        `cargo_invocation`, at the cost of a much longer log.
    - |-
        `SWEEP_MAX_SIZE` and `SWEEP_HARD_MAX_SIZE` are now validated and must look like `120GB`. The old shell
        passed any value through to cargo-sweep. The integer settings keep the old "must be a non-negative
        integer" message, and an empty value still means the default.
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
        On Windows, a failed task replacement restores the saved previous definition whenever the surviving action
        differs from it (runner, arguments, or working directory), not only when no task survives. Restoring only on
        a missing task is one condition in `Install-SweepSchedule` plus the test's variants.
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
message-to-agent: |-
    Phase 3 replaced every interim piece Phase 2 listed. Unix: `scripts/sweep-schedule.py <linux|macos>
    <install|uninstall|status>` owns registration and inspection; `linux-cargo-sweep.sh` and `macos-cargo-sweep.sh`
    are the runners (no frozen roots) and delegate the other operations to it. `sweep-report.py --status` imports
    it lazily; `--schedule-summary` is gone. Windows: `scripts/windows-sweep-schedule.ps1` owns install, uninstall,
    status, and the preview's schedule line; `Install-SweepSchedule`/`Uninstall-SweepSchedule` take a task-name
    parameter so fixtures use a throwaway task. Remote: Unix streams a tar of six files over `ssh -T` to a fixed
    `bash -lc` loader; Windows sends a Base64 JSON bundle on stdin to `scripts/windows-sweep-remote.ps1` passed as
    `-EncodedCommand` (about 6,020 of 8,191 characters).
    Tests: `python3 -B scripts/test-sweep.py` runs 43 tests in about 3 s (ScheduleTests, WindowsDispatchTests are
    new). The Python fake `ssh` skips options through `--` and runs non-probe commands through `sh -c`. The
    Windows fixture passes 21 on build-win with the deny-ACE assertion skipped; stage it into a fresh
    `%TEMP%\sweep-p*\scripts` together with all five PowerShell scripts plus `windows-sweep-remote.ps1`.
    Windows run cases defer (and fail their assertions) if a cargo/rustc process is running on build-win.
    Not yet exercised: a real systemd install, the Unix remote dispatch against a real host (only via the fake
    ssh), and the Python ScheduleTests on bolt. `storage-preflight.sh -RepoRoot` still has only `bash -n`
    coverage. Docs (`docs/kache-strategy.md`, `docs/initialization.md`) still describe `--schedule-summary`
    and the old schedule output; Phase 5 owns them.
    Live state: this host's real timer is the broken legacy one (runner and directory missing, journal 203/EXEC);
    build-win's real task likewise names a missing runner and directory. Both were left untouched.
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
| Target inside an unselected checkout or nested clone, equal to a checkout, or containing one is skipped with reason and users; absent external target eligible and marked absent | `test_targets_outside_the_selected_checkouts_are_skipped_and_named`; Windows "targets outside …" |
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
    - Pass order: each owner's targets get the incremental, `--installed`, and `--time` passes; then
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
| Windows `-RepoRoot` limits the run; dry run writes no log; the partial exit code passes through `Tee-Object` | Windows "the public script limits -RepoRoot runs and writes no log for a dry run" |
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
      with `%` escaped. Marker-paired lines and the exact old markerless signature belong to the schedule;
      every other line is kept byte-for-byte.
    - Linux snapshots the unit files, link, crontab, and timer state before changing anything. It retires
      the other provider first, and on failure restores everything and prints the registration that
      survived. A user-manager endpoint that does not answer blocks a migration to cron and changes nothing.
    - launchd: the plist is staged beside the target and checked with `plutil -lint`. Install then boots out
      the old job, replaces the plist atomically, and bootstraps it in `gui/<uid>`, or `user/<uid>` when
      there is no GUI domain. A failure restores the old plist and loaded state. Uninstall checks both
      domains.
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
      and the last logged outcome from the registered log.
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
    - a real systemd or launchd install, which Phase 5 covers on the rigs with temporary data
    - `just cross-check`, which does not cover `scripts/`; build-win was exercised directly instead
    - the Python `ScheduleTests` on bolt (the earlier stall of freshly written fake tools over SSH)
