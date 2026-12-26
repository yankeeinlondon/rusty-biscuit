# Build Hosts

Part of the `os` skill; [SKILL.md](SKILL.md) is the index.

Remote build hosts are declared only through environment variables, never
named in scripts or docs. A set variable means "that host is reachable from
here"; an unset one means "not from here". Run `env | grep '^BUILD_'` before
planning cross-OS evidence, and say which hosts were declared when you report.

| Variable | Provides | Notes |
|---|---|---|
| `BUILD_LINUX` | Native Linux | Has `tmux` and `wezterm`, but no `Xvfb`, `kitty`, or `xdotool`, so X11 Level 3 tests skip there. Run those in Docker instead ([macos.md](macos.md)). It has no `rsync` (copy a tree with `tar` over `ssh`) and no Chrome or Chromium, so a Linux browser reading runs in Docker too. It has no Docker either, so the distribution build's pinned container runs on this Mac instead. Its Python has neither `pip` nor `ensurepip`, so `python3 -m venv` fails. For a throwaway install, use `python3 -m venv --without-pip venv` and run pip from a copied pip wheel (`venv/bin/python pip-24.2-py3-none-any.whl/pip install …`). Do not install packages on it. |
| `BUILD_WIN` | Native Windows, with PowerShell as the remote shell | Git's stderr appears as a red `NativeCommandError`; ignore it. Redirecting a native program with `*>` wraps each stderr line in a `RemoteException` record hard-wrapped at console width, so a long line splits; read structured output from a file the program writes. `scp` to a non-system drive spells the drive in the path: `"${BUILD_WIN}":/B:/coding/…`. |
| `BUILD_WSL` | A WSL2 Ubuntu guest | `cross-check` runs CI's archive mode here ([wsl.md](wsl.md)). For ad hoc commands, wrap them in `bash -lc`: non-login shells do not have `~/.cargo/bin` on `PATH`. It has no Docker. `pip3` exists, but `ensurepip` does not, so `python3 -m venv` fails there too; use the `--without-pip` approach above. |
| `BUILD_MACOS` | A macOS host other than this one | Same flow as Linux. |

Each value is an SSH destination (an `~/.ssh/config` alias or `user@host`).
For scripts streamed to WSL, use `bash -lc "exec bash -s"`. The rig returns 1 from
`bash -ls` when `set -e` is active and its logout hook runs without a terminal,
even after an explicit `exit 0`.

Call it as `ssh -o BatchMode=yes "$BUILD_WSL" …` so a missing key fails fast
instead of prompting. OpenSSH 10 prints a `post-quantum key exchange` warning
on every connection; it is noise. `cross-check` passes `-o WarnWeakCrypto=no`
only when the local client supports that option, because older clients
refuse to connect with it. In zsh, `"$BUILD_LINUX:path"` applies the `:s`
history modifier and mangles the destination; write `"${BUILD_LINUX}:path"`.

## `just cross-check`

`just cross-check <package> [--os linux|windows|wsl|macos|all] [nextest args]`
(`scripts/cross-check.sh`) works like this:

1. It commits your working tree, including tracked edits and untracked
   non-ignored files, as one throwaway commit on top of `origin/<branch>`
   (or `origin/main` if the branch is unpushed).
2. It ships that commit as a `git bundle` and checks out a standing clone at
   it.
3. It runs the package's L1 suite with the package's declared CI `features`.

Your branch, index, and stash stay untouched, and nothing gets signed. That
commit is the plan's `head`, which archive mode requires: `ci-build` refuses
any checkout that is not `plan.head`, or whose tracked tree is dirty.

- **OS selection.** `--os` takes exactly one value; a comma list is rejected.
  `all` (the default) skips the local OS and names it in the banner. It
  errors if no other OS is declared. An explicit `--os` runs even when it
  matches the local OS, and errors if that host is undeclared.
- **Narrowing a run.** Pass plain nextest name filters
  (`just cross-check claudine-cli --os macos loop_break::a_break_from`). A
  filterset with parentheses (`-E 'test(=…)'`) does not survive the recipe
  and remote shells: the run fails with a shell syntax error, no test runs,
  and the summary still prints `pass`. Confirm the `Summary` line's test
  count before trusting a narrowed run.
- **Archive vs native mode.** By default every leg runs CI's nextest archive
  mode, with the builder's target dir hidden; on `wsl` it catches failures
  that only the `wsl2-ubuntu` CI leg would see. `--mode native` runs the
  native `just _expected_manifest` / `just _test` recipes in the standing
  clone (PowerShell on `windows`, never a WSL process) with the plan's
  features, after `git clean -fdxq -e /target` removes every ignored file
  but `target/`; on `wsl` it is always smoke, since CI runs WSL2 only from
  an archive. Either mode can prove `windows-latest`; `just ci-seed` runs
  Windows legs native, which skips producing an archive. `--mode archive` is explicit archive, and refuses a build flag
  (exit 2). Without `--mode`, any Cargo build flag (`--features`,
  `--all-features`, `--no-default-features`) switches *every* host to plain
  `cargo nextest run`, with no tier filter, no capture, and no published
  observation. In archive mode a target selector (`--test l1`, `--lib`) gets a
  usage error from `--archive-file` and the leg fails.
- **Filtering.** Positional args are nextest test-name substrings, and
  nextest ORs them together. A binary name matches nothing ("0 tests run").
  Arguments are re-split by a shell on each side. A filterset with spaces,
  `|`, or parentheses (`-E 'test(/a|b/)'`) breaks: `just` drops the quotes,
  and the Windows leg's recipes re-split it even when you call the script
  directly. Pass several substrings instead, for example
  `just cross-check claudine --os windows claudine_schemas composition::schema`.
  A filtered run is targeted evidence only.
- **Suites that run Cargo themselves** (trybuild compile-fail, fresh-output
  compiles) are `slow_`, which the L1 recipe's filter excludes, so an archive-mode run
  cannot select them; a crate outside the workspace has no archive at all. Run them in
  native mode with a build flag:
  `./scripts/cross-check.sh --os all schematic-runtime --all-features --test l1 -E 'test(/(^|::)slow_/)'`,
  or `… schematic-schema --all-features --manifest-path schematic/schema/Cargo.toml`
  for the generated crate. Schematic's fresh-output guard builds `--offline`
  against `schematic/schema/Cargo.lock`, so a host whose Cargo cache lacks a
  crate fails it with "failed to download … --offline was specified". That is
  a cache gap: `cargo fetch --manifest-path schematic/schema/Cargo.toml` on
  that host fills it, as CI's build job does.
- **Check what ran.** Before you trust a result, check the banner
  `cross-check: <pkg> @ origin/<branch> (<sha>) + N changed file(s) as <rev>`.
  `--no-tests=pass` means a green leg does not prove that a `cfg`-gated test
  ran, so look for its PASS line, or tee the output to a file.
- **Level 2 remotely.** Set `BISCUIT_TEST_REQUIRED_BACKENDS` in your shell
  (`cross-check` forwards it). Otherwise a backend the host lacks makes the
  test skip, and nextest still prints PASS. The Unix legs never read the
  remote `~/.config` (`GIT_CONFIG_GLOBAL=/dev/null`, empty
  `XDG_CONFIG_HOME`), so a down NAS cannot fail them.
- **Remote output.** A remote test failure does not show child-process
  stderr. If a probe must be read back, have it append to a file in the clone
  dir and `Get-Content` or `cat` that file over SSH.

### Publication

A captured leg builds the tested revision's own `evidence-client` on the
host and runs `capture begin` in the checkout its tests read, once before
the tests and once after. It ships both sessions (and an archive leg's
verified build manifest) in `<reports>/capture`. Under `r2` and `paused`,
`evidence-client publish-receipt --kind rig` judges the leg by those facts,
not by its host. The run reads the activation once (`evidence_client.py
activation`, printed as `evidence generations: …`). Unless it is `active`
the script requests version-1 records, which are still filed for
`wsl2-ubuntu` and `windows-latest` only, so a Linux or macOS leg prints
`<environment> is not a rig environment for a version-1 record`; `active`
passes `--plan-generation 13` and `--proof-writes attempt-proof`, and any
environment can then be filed. When the activation refuses writes, no leg is
offered to the client at all. It publishes a `rig` observation for the leg's own
environment only when all of these hold:

- the captured tree is exactly the outgoing `HEAD`'s tree (an uncommitted
  throwaway tree prints `the remote tested tree … is not this head's tree`),
  and both sessions bind the same plan and cell;
- the head has a scope, decided by where it is and never by the rig:
  `main` when `origin/main` reaches it, else the current branch the script
  passes as `--branch` (a detached unmerged head, or a local `main` ahead of
  `origin/main`, has none), and the plan has the leg's cell;
- the checkout was clean before the run and unchanged after it;
- the capture is not smoke: the filter is none or exactly the planner's
  `BISCUIT_TEST_NARROW` narrowing (forwarded nextest arguments are always
  smoke), features match the plan, and a native leg is not on `wsl2-ubuntu`;
- an archive leg's archive passed `_ci_build_verify`;
- the leg reported `cross-check-manifest-exit: 0`.

Under `paused` a qualifying leg is kept as a local pending bundle (exit 4)
and nothing is uploaded; `r2` submits it to the public Git inbox. Under
`notes` the legacy `observation_notes.py` publisher still records
archive-mode `wsl2-ubuntu` and `windows-latest` legs only, from the tree,
dirty, and filter markers.

Any other run prints `cross-check: publishing no <environment> observation -
<reason>`. A completed failure is published as a failing observation. A
missing or malformed report, an empty expectation, or a run that never reached
its tests publishes nothing.

The leg leaves its staging dir (`manifest.jsonl`, `L1/<package>.xml`,
`expected-L1.json`) at `<clone dir>/cross-check-<run id>-reports`. The
orchestrating host fetches it and then deletes it remotely. `completion.py`
and the publisher run on the orchestrating host, because the Windows host
has no usable `python3`. Evidence lands under
`${BISCUIT_CI_EVIDENCE_DIR:-~/.rusty-biscuit/ci-evidence}/<head>/<environment>/`.

Exit statuses:

- **75** is `BUSY` (the lock is held) and **255** is `UNREACHABLE`; nothing
  ran in either case.
- An interrupt prints `cross-check: <os> interrupted; no observation
  recorded` and keeps the observations of earlier legs.

### Standing clones

Each host keeps one clone per originating checkout, at
`<coding dir>/<local host>--<worktree>/rusty-biscuit`:

- `<coding dir>` is the host's own `CODING_DIR`, or `~/coding` if that is
  unset. It is resolved over SSH and printed as `clone: <host>:<dir>`. **On
  Windows, keep `CODING_DIR` set to the large volume.** If it is unset, the
  clone falls back to the small `C:` system drive, which has filled and frozen
  the host before.
- `<local host>--<worktree>` is the machine running `cross-check` plus the
  worktree's directory name (`main` for the main checkout), lowercased. Runs
  of `-` in the host name collapse, so the first `--` is always the
  separator.

**Lock.** A run holds `<clone dir>/.cross-check.lock` for its whole
reset/checkout/test sequence. The lock is a directory with an `owner` file, so
two runs from the same checkout queue instead of clobbering each other. A
waiter gives up after 30 minutes with exit 75. A lock left by a dead run is
reported but never removed automatically; only its owner removes it. Never
work in a standing clone directly.

**Pruning.** Before a leg starts, each selected host retires every unlocked
clone that is either:

- **stale**: a `<this host>--*` clone whose worktree no longer exists here
  (absent from `git worktree list`, or marked `prunable`); or
- **expired**: any clone last used `CROSS_CHECK_MAX_AGE_DAYS` (default 3) or
  more days ago, judged by its `.git/FETCH_HEAD` time.

A third rule covers **standalone clones**: a Git clone of this repository
(`origin` ends in `rusty-biscuit`) directly in the coding dir, outside the
`<host>--<worktree>` layout, like a second checkout made by hand. It is
**abandoned**, and retired together with its linked worktrees (wherever they
live, plus a parent folder they leave empty), when both hold:

- nothing in it has been used for `CROSS_CHECK_ABANDONED_DAYS` (default 7)
  days: the newest of `.git/HEAD`, `.git/FETCH_HEAD`, and the HEAD reflog of
  the clone and each linked worktree (the `.git` folder's own date moves on
  every tool's read, so it is not used); and
- nothing in it exists only there: no stash, no branch or worktree HEAD with
  commits missing from every remote-tracking ref, and no uncommitted or
  untracked file in the clone or any linked worktree.

An idle clone that fails a check is kept and listed with the reason (`kept
<name>: unused, but a branch has commits on no remote`); a check that cannot
run keeps it too. Clones of other projects are never considered. "Pushed"
means reachable from a remote-tracking ref as of the clone's last fetch; the
rule does not fetch.

Retiring renames the clone to trash and deletes it in the background. On
Windows the delete starts through WMI, because OpenSSH kills session
children, and uses a `\\?\` path for deep trees. `just cross-check-refresh
[--os …] [--dry-run]` (`scripts/cross-check-hosts.sh`) applies the same rules
to every declared host and then to this machine's own `CODING_DIR`, deletes
synchronously, and reports sizes and the space reclaimed. The local pass never
considers the checkout the command was started from, and runs alone when no
build host is declared (a build host refreshing itself). `just
cross-check-test` runs the rules' tests on Unix; the PowerShell twin is
checked on a Windows host with `just cross-check-refresh --os windows
--dry-run` there.

**Never run `cross-check` from a scratch clone that is not a worktree of the
real repository.** The stale rule keeps only clones that this checkout's
`git worktree list` names. A scratch clone therefore deletes the warm clones
of every live worktree on that host. To rehearse, use a linked worktree, or
publish from fetched files with `observation_notes.py publish-receipt --kind
rig`.

**A stopped leg leaves its run folders, and build-wsl's disk fills.** Each
leg writes `<clone dir>/cross-check-<host>-<pid>-<time>-{build,consume,…}`
(1–3 GB each) and removes them only when it ends normally; a leg whose local
`just cross-check` is killed leaves them, and the lock if it held one. On
build-wsl one clone's target dir reached 70 GB, and the shared disk went from
29 GB to 0 free within three legs; a full disk shows as `unable to write
file` during checkout or `No space left on device (os error 28)` while
compiling, and the summary says `the run never reached its tests`. That is
not a test failure: with no leg running (`pgrep -af "nextest|cargo "`), remove
the leftover run folders and `rusty-biscuit/target/<triple>/debug/incremental`
of your own clone, `git worktree prune` in it, and rerun. The login shell
there is zsh, where an unmatched glob aborts the whole command line, so wrap
cleanup in `bash -c`. On an otherwise idle rig (measured 2026-12-18),
`claudine` took 21 minutes on WSL2 and 22 on Windows, and `claudine-cli` 51
and 53; one agent background job may run for two hours, so queue these two
packages in a job of their own.

**Working around a stale lock** (Linux). Make a private clone that only
*reads* the standing one: `git clone --shared --no-checkout <clone
dir>/rusty-biscuit ~/scratch/<name>`. Send any missing base commit as a
`git bundle` instead of fetching into the standing clone. Apply your changes
as a `git diff --cached --binary <base>` built with a temporary
`GIT_INDEX_FILE`, so untracked files come along. Run recipes through
`bash -lc`, and delete the scratch dir afterward, since nothing sweeps it.

## Host traps

- **A login shell returns its `~/.bash_logout` status, not the script's.**
  The WSL guest's `~/.bash_logout` runs `clear_console`, which fails without a
  TTY, so `ssh <host> 'bash -l <script>'` returns 1 after every test passed.
  `cross-check` sends `bash -lc 'bash "$0"' <script>` instead. Suspect this
  whenever a login-shell remote command reports a failure that the output
  contradicts.
- **A Windows leg and a WSL leg running at the same time slow each other
  severalfold.** Measured 2026-12-07 on `claudine-cli` L1: together, WSL took
  2,599 s with 1,907 tests at or above 5 s and Windows 2,147 s with 1,431;
  one at a time, WSL took 878 s with none and Windows 1,291 s with 499. A
  macOS leg alongside either changes nothing. When a slow-test count from
  these two rigs matters, run `--os windows` to completion before starting
  `--os wsl`; a timing from an overlapped pair says nothing about the test.
- **To time tests one at a time on a rig, add `--test-threads 1` and the test
  names.** `just cross-check claudine-cli --os windows --test-threads 1
  <name> <name> …` runs the named tests serially on an otherwise idle rig.
  The expected-test listing refuses the flag (`cross-check-manifest-exit: 1`),
  so the leg publishes no observation; the tests still run and each `PASS [
  …s]` line is that test alone. Keep a batch to about fifty names: the list
  travels on one command line. Measured 2026-12-07: the 499 `claudine-cli`
  tests at 5.0–8.4 s in the Windows package run took 2.2–5.0 s this way
  (median 3.0 s), so a Windows package figure near 5 s is mostly competition
  for the rig, not the test.
- **A `macos` leg builds its archive, then fails with `just: command not
  found`.** Fixed on bolt on 2026-12-07 by installing `just` into
  `~/.cargo/bin` (the Homebrew copy was removed). Before that, `just` was only
  at `/opt/homebrew/bin/just`, and the bash login profile that `cross-check`'s
  `bash -lc` reads leaves `/opt/homebrew/bin` off `PATH`; `~/.cargo/bin` is on
  it. The leg prints `macos FAIL` without running a test. Every package fails
  the same way, so it is the rig, not the change; check with `ssh bolt 'bash
  -lc "command -v just"'`. Any tool a leg needs must be in `~/.cargo/bin` or
  another directory on that bash `PATH`: a Homebrew-only tool fails the same
  way. Seen 2026-11-23 and 2026-12-07. If it recurs, the area's own recipe runs in
  the standing clone with the path set:
  `ssh -o BatchMode=yes bolt 'export PATH=/opt/homebrew/bin:$HOME/.cargo/bin:$PATH; cd ~/coding/<local host>--<worktree>/rusty-biscuit/<area> && just test --no-fail-fast'`.
  The clone is at the tree the failed leg printed as `cross-check-tree`.
- **A `-E 'test(…)'` filterset does not survive a cross-check leg.**
  `just cross-check <pkg> -E 'test(/x/)'` fails locally with `syntax error
  near unexpected token` because the recipe re-splits its arguments, and
  `scripts/cross-check.sh … -E 'test(/x/)'` fails the same way on the rig,
  inside `_expected_manifest` and `_test`. Pass plain substring filters, which
  need no quoting: `scripts/cross-check.sh --os windows claudine-cli
  setup_command:: registrations_command::`.
- **`build-linux` can run out of memory linking Darkmatter's archive.** A
  `just cross-check darkmatter --os linux` compile builds every target together,
  `browser` included, and the kernel kills `ld` (`collect2: fatal error: ld
  terminated with signal 9`); SSH then stops answering for minutes. The cause is
  the host, not the change. Do not retry the archive build: a build flag selects
  plain nextest, so `--features effects-instrumentation,work-counters --test l1`
  links only L1 (2026-11-05).
- **A `wsl` leg times out on port 22 while `BUILD_WIN` answers.** The guest
  is stopped, not unreachable. `ssh "$BUILD_WIN" 'wsl.exe -l -v'` shows
  `Stopped`, and `ssh "$BUILD_WIN" 'wsl.exe -d <distro> -e true'` boots it.
  If the guest's sshd hangs while the distro is running, run commands through
  `wsl.exe -d <distro> -e <argv>` from the Windows side and strip NULs from
  the output.
- **`BUILD_WIN` and `BUILD_WSL` are usually one machine.** Do not run a
  `--os windows` leg while a `--os wsl` leg is compiling. Commit memory runs
  out (`The paging file is too small … (os error 1455)`), and the Windows
  clone's `target\` is left poisoned, so the retry fails with `E0463: can't
  find crate`. Run the legs one after another, and discard a clone whose build
  hit 1455.
    - Even when both legs pass, their slow-test lists are inflated by the
      overlap. On 2026-12-10, overlapping legs recorded 531 slow `claudine-cli`
      tests on Windows and 228 on WSL2. The same tests measured alone on
      Windows ran in 1.0–4.6 s. Before you attempt a speed fix on a slow test
      seen in an overlapped run, measure it alone with a positional filter
      (`./scripts/cross-check.sh claudine --os windows <test-name>`).
- **Windows `PATH` tools are Cygwin's.**
  - `python3` is a broken shim; use `py` for anything that runs
    `scripts/ci/*.py`.
  - `tar` cannot open `C:\…` paths; use
    `& "$env:SystemRoot\System32\tar.exe"`.
  - `bash` is Cygwin's (`CYGWIN_NT`, `/cygdrive/b`). To run a script the way
    a Git Bash user would, call `& "C:\Program Files\Git\bin\bash.exe"`
    (`MINGW64_NT`).
  - `jq` (Cygwin's) and `just` both work, so `_expected_manifest` runs there.
- **The Windows host covers both kache qualification outcomes.** Its two
  volumes are ReFS and NTFS. A scratch dir on the ReFS volume plus a scratch
  `LOCALAPPDATA` keeps a `scripts/kache-host.sh qualify` probe away from the
  real store and user cache.
- **Git for Windows has its own 260-character path limit.** Setting
  `LongPathsEnabled` in the registry is not enough. The clone needs
  `core.longpaths true`, which `cross-check` sets.
- **Ad hoc PowerShell.** `scp` the script over and run it with `-File`.
  Piping it into `powershell -Command -` reads it line by line and silently
  drops multi-line blocks. The remote shell is PowerShell, so use `$env:TEMP`,
  not `%TEMP%`, and quote it for your local shell. When an inline argument
  needs a `$`, use `-EncodedCommand` (UTF-16LE base64).

  ```sh
  scp -q probe.ps1 "$BUILD_WIN":AppData/Local/Temp/probe.ps1
  ssh -o BatchMode=yes "$BUILD_WIN" 'powershell -NoProfile -ExecutionPolicy Bypass -File $env:TEMP\probe.ps1; Remove-Item $env:TEMP\probe.ps1'
  ```
- **Remote processes outlive local ones.** Stopping a local background task
  does not stop a backgrounded remote PowerShell pipeline. Kill the parent
  `powershell.exe`, or it starts the next cargo command.
- **Use the gates.** Run remote work through `just` recipes rather than raw
  `cargo`, so timing records and preflights apply. After you `scp` a single
  file into a clone, confirm that `git status --short` shows only that file.

## Storage

Disk-space crises are handled by the `storage-strategy` skill. What
`cross-check` users need to know:

- `just` recipes run `scripts/storage-preflight.sh`, which refuses to build
  below 50 GiB free (`BISCUIT_BUILD_MIN_FREE_GIB`). When it refuses, free
  space or use another host; do not work around it.
- **Never override `CARGO_TARGET_DIR` on the Windows host.** No Cargo config
  pins the target directory: each clone builds into its own `<clone>\target`,
  which sits on the `CODING_DIR` volume because the clone does. An override
  pointing anywhere else can fill the small system drive and freeze the host.
- Use `just sweep [host|all]` for the Cargo sweep and `just sweep-status [host|all]` for
  projected free space, cleanup savings, and the sweep schedule. Omit the host
  to run locally, pass an SSH destination, or use `all` for this machine and every
  configured `BUILD_*` destination. Use `just install-sweep` from any worktree
  to register the local schedule; it anchors in the primary checkout and
  covers every live worktree at each run. A remote target runs the caller's
  sweep scripts against `$CODING_DIR/rusty-biscuit`; a Windows target falls
  back to its installed Cargo sweep task's directory, and the cross-check
  clone for the calling worktree is the final fallback on every OS. A WSL
  target sweeps inside the guest.
  For Windows-side VHDX compaction, see `docs/kache-strategy.md`.
- No scheduled sweep covers standing clones or scratch checkouts.
  `cross-check-refresh` is how clones get retired, including standalone
  clones of this repository left in `CODING_DIR` (2026-11-01: a three-week-old
  second checkout and its worktree held about 100 GiB of `B:` on `build-win`
  and pushed it under the 50 GiB build floor). Scratch checkouts outside
  `CODING_DIR` are not covered: delete your own scratch targets, on Windows
  and inside the WSL guest, before you report.
- **Sweeping a clone's target on `build-win` can free nothing.** The volume
  is ReFS and builds go through kache, so `target\` files are block clones of
  the kache store. On 2026-11-11 `windows-cargo-sweep.ps1 -MaxSizeGB 40` on
  `bolt--main` reported "Cleaned 15.86 GiB" and the volume's free space did
  not change (46.6 GiB, still under the floor). Judge a sweep by
  `Get-PSDrive B` before and after, not by its own report; the space is held
  by the store, which is the `storage-strategy` skill's to trim.
- **A full volume looks like a different bug.** On Windows it can show up as
  `scp … Failure`, `unable to write file`, `Could not reset index file`, or
  `os error 112`. The WSL guest's VHDX lives on the large volume, so SSH to
  `BUILD_WSL` failing with `Connection reset` at key exchange is the same
  problem. When both legs fail together, check free space first:
  `ssh "$BUILD_WIN" "Get-PSDrive"`, and `df -h ~` in the guest.

## Compiler cache on the hosts

Never build through kache where the filesystem doesn't qualify (see
`docs/kache-strategy.md`). Where it does qualify (APFS on macOS, ReFS on the
Windows rig), standing clones and scratch checkouts may build through kache,
and their results are valid evidence, exactly as macOS host runs have always
been. The rule exists because of `build-linux` (2026-10-06): ext4 cannot
clone, so a kache that a `/usr/local/bin/cargo` shim had switched on restored
cached outputs as read-only hard links into `target/`, and the next rebuild
failed with "is not writeable". On a filesystem that clones, cached outputs are
ordinary writable copies.

The Unix remote prelude of `cross-check` therefore exports `RUSTC_WRAPPER=""`
and `RUSTC_WORKSPACE_WRAPPER=""` for the Linux, WSL, and macOS legs. That is
what the Linux and WSL hosts need, and stricter than necessary for a
qualifying macOS host (`BUILD_MACOS` is reserved and no recipe uses it yet).
The Windows leg sets no override, so on the ReFS rig it builds through kache
whenever the rig has it switched on. Exporting the variables as empty is
required, because unsetting is not enough: host config or a `cargo` shim can
bring a wrapper back. Do the same in a private
scratch checkout on a host that doesn't qualify.
A test that needs Cargo's own `target/<profile>/incremental` must set them
empty too: the macOS host's `~/.cargo/config.toml` sets
`build.rustc-wrapper = "kache"`, and a kache-wrapped build leaves no
incremental directory even with `CARGO_INCREMENTAL=1` (found 2026-12-02).

- **"Output not writeable" in a Linux archive build** means the target holds
  read-only, cache-linked artifacts: they share device/inode with kache store
  blobs, because reflink failed on that filesystem. To repair a clone:
  1. Take its `.cross-check.lock`.
  2. Confirm the links against the store by device/inode.
  3. Unlink those artifacts, or replace them with independent writable
     copies.

  **Never chmod a shared artifact**, because that changes the cache blob too.
  A feature flag is not a fix: it only switches to different coverage.
- **Timing a "kache off" build on the macOS dev host.** Its
  `~/.cargo/config.toml` sets `rustc-wrapper = "kache"`, and kache
  `cc`/`gcc`/`clang` shims (`~/.local/lib/kache/shims`) are on `PATH`. Set
  `RUSTC_WRAPPER=""` and remove the shims from `PATH`. Otherwise the second
  "clean" build restores the first one's dependencies.
