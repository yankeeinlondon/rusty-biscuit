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
message-to-agent: |-
    Phase 1 added the scope modules only; nothing calls them yet. Phase 2 wires them in.
    Unix: `import sweep_scope` (scripts/ is on sys.path when sweep-report.py runs from scripts/). Use
    `select_roots(argv_roots, launch_dir)` then `collect_targets(selection)`; each `Target` has `owner.cwd`
    (Cargo working directory), `manifest` (pass to nonrecursive cargo-sweep), `path` (set CARGO_TARGET_DIR
    for the child only), `users`, and `present`. `TargetScope.skipped` and `.issues` must be reported, and a
    non-empty `issues` makes the preview incomplete. Call `revalidate(target)` before each destructive pass.
    `selection.protected` is the orphan-pass protection list. `ScopeError` has `.location`, `.code`, `.detail`.
    Windows: dot-source `windows-sweep-scope.ps1`; `Get-SweepSelection -Anchor <dir> [-Roots @(<RepoRoot>)]`,
    `Get-SweepTargets -Selection $s -CargoPath $cargo`, `Test-SweepTarget`, `Get-SweepVolumeSpace <path>`
    (volume root, serial, total, free), and `Invoke-SweepProcess` (explicit cwd, env add/remove, raw stdout).
    The contract marker `# sweep-schedule-contract: 1` is only in the two scope modules so far; add it to
    sweep.sh, sweep-report.py, cargo-path.sh (and the Windows policy module) in the change that makes each
    one use the new scope, and to the runners/schedule module in Phase 3.
    Testing: `python3 -B scripts/test-sweep.py` (20 tests). Windows fixture: stage windows-sweep-scope.ps1 and
    test-sweep-windows.ps1 with scp to %TEMP% on build-win and run `powershell.exe -NoProfile -NonInteractive
    -ExecutionPolicy Bypass -File ...` (the SSH shell is PowerShell 7, the scripts target 5.1; see the new
    "Windows PowerShell 5.1 scripts" section of .claude/skills/os/windows.md for traps). On bolt, never exec
    a freshly written fake tool over SSH: it stalls forever; inject replies in-process instead
    (.claude/skills/os/macos.md). The CI scope calculator maps scripts/*.py to package repo-deps, so the
    phase gates are `just test repo-deps` and `just _lint repo-deps` from the repo root.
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

