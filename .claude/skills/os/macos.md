# macOS

Part of the `os` skill; [SKILL.md](SKILL.md) is the index.

macOS is the primary development host. Most traps here are about what it can
do for the *other* operating systems, and about host conditions that look like
repository defects.

## Paths

- **APFS rejects non-UTF-8 filenames** (`EILSEQ`, "Illegal byte sequence",
  error 92), and also some valid ones such as `U+FDD1`. A fixture cannot create
  such a path in the worktree (Linux can). Git can still record one: build it
  through the index and commit trees (`git2::Index::add_frombuffer` with raw
  bytes) and compare committed-tree output, as sniff's
  `filesystem::git::changed_paths_tests` does. Or build a catalog of
  nonexistent paths under a canonicalized temporary root, or gate the test to
  an OS whose filesystem allows such names.
- **`/var` and `/tmp` are symlinks into `/private`.** A `tempfile` path and the
  path a child process reports have different spellings. Canonicalize before
  you compare (see `launched_spelling` in
  `claudine/cli/tests/l1/ctx_launch_anchor.rs`). This is the macOS form of the
  Windows short-name trap ([windows-paths.md](windows-paths.md)).
- **Reproduce the `/var` split on Linux** by pointing `TMPDIR` at a symlink:
  `mkdir -p /tmp/real && ln -sfn /tmp/real /tmp/link && TMPDIR=/tmp/link just
  test-slice '…'`. Fixtures then spell paths `/tmp/link/…` while the CLI
  resolves `/tmp/real/…`, and a lexical path comparison fails exactly as on
  macOS (the Claudine dry-run check's "root wrote this inherited value" test
  reproduced all three of its macOS failures this way).
- **The `/var/…` spelling is a substring of `/private/var/…`.** A helper that
  asks "which spelling does this message contain" and tries the raw one first
  always answers "raw" here, even when the message holds the canonical one.
  Try the canonical spelling first (`reported_source` in
  `claudine/lib/src/composition/sequence/task/tests.rs`).
- **A temp path here is about 50 characters longer than on Linux**
  (`/var/folders/<2>/<30>/T/…`). A log entry that prints one wraps earlier in
  an 80-column test terminal, so a sentence the test looks for can be split
  across two lines with a `┃` bar between them. Linux, Windows, and WSL do not
  show it. Before `contains`, replace `┃` with a space and collapse
  whitespace; `replace('\n', " ")` alone leaves the bar in.
- **The same split happens in production.** `current_dir()` is physical
  (`/private/var/…`), while `$HOME` keeps the spelling it was set with
  (`/var/…`). A lexical `launch == home` check silently misses. An in-process
  test that builds both paths from one `TempDir` spelling cannot see this; an
  L1 subprocess launched from the fixture `$HOME` can. Compare with
  `fs::canonicalize` where two such spellings meet, as Claudine's
  `with_prompt_magic_roots` does.
- **Cargo spells a package's path from what it was handed.** `cargo metadata
  --manifest-path /var/…/Cargo.toml` reports `/var/…`, while `cargo tree` run
  with its current directory there reports `/private/var/…`. repo-deps'
  `feature-attribution` matched no workspace member under a temporary copy
  until both commands were given the same absolute `--manifest-path`.
- **Composition meets both spellings inside one request.** A transcluded
  child's path arrives canonical (`/private/var/…`) while its opening record,
  `$HOME`, and the request's repository root keep `/var/…`. Every lexical
  `starts_with`/`strip_prefix` between them then fails: a child loses its
  checkout's root (bare `$schema` names stop resolving), a schema's base dir
  falls outside its tree (`CwdOutsideBaseDir`), and a report shows an absolute
  path where `notes.md` was expected. Show a path relative to the launch
  directory through `darkmatter::findings::launch_relative`, and keep a
  context and the path judged against it in one spelling
  (`SourceRepositories::own_repository_derivation`, `schemas::base_dir_for`).
  Linux CI never sees this; reproduce on `BUILD_MACOS`.
- **A selected file crosses requests in either spelling.** A sequence opened
  as `/var/…` hands its task a file below `/var/…` while Git, and so the
  task's launch root, reports `/private/var/…`. The task then spells the file
  absolute instead of checkout-relative, or (when the sequence's own
  `for_source` context fails containment) reports `missing-context`. Launching
  `claudine sequence` through a symlinked parent on Linux
  (`workspace/alias -> cwd`, `ambient_context(&alias)`) reproduces both; see
  `with_file_provenance::file_value_a_sequence_*_through_an_aliased_checkout_*`.
  Fixing it by respelling a document's path changes what reports print for it
  (`reference_report_baselines` on macOS), so check those baselines whenever
  path spelling changes.
- **macOS sweeps old files under `/tmp` but leaves populated directories.** A
  git worktree there loses its small `.git` pointer file first, and
  `git worktree list` then shows it as `prunable`. That is not corruption: run
  `git worktree prune`. Keep long-lived worktrees under `~/.claudine/worktrees`.
- **Case-insensitive APFS folds by a Unicode rule, not by `to_lowercase()`.**
  `ς` opens a stored `Σ`, and `ß` opens a stored `SS`. To tell whether a
  spelling is the stored one, compare against an exact `read_dir` entry, never
  against folded strings. If the parent can be traversed but not listed (mode
  `0111`), `fs::canonicalize` still reports the stored final name, unless that
  name is a symlink. biscuit-file's absolute-glob spelling check relies on both
  facts.
- **Temporary directories can be case-sensitive.** `cfg!(target_os = "macos")`
  does not mean a name with different casing will open. Probe the fixture
  directory's behavior, and keep the exact-name and mismatch assertions for
  both filesystem types. To reproduce without admin rights or a window, create
  and attach an HFSX image, then point `TMPDIR` at it:

  ```sh
  hdiutil create -size 40m -fs HFSX -volname case-test -type UDIF /tmp/case-test.dmg
  hdiutil attach -nobrowse -mountpoint /tmp/case-test-mount /tmp/case-test.dmg
  TMPDIR=/tmp/case-test-mount just test   # then detach and delete the image
  ```
- **`dirs::home_dir()` honors `HOME` here but not on Windows.** That is why a
  hermetic-home test passes on macOS and reads the real home directory on
  Windows. Use `biscuit_file::home_dir()`, which follows `USERPROFILE` on
  Windows. A fixture that sets both variables then lands in the same place on
  every OS.
- **A Unix socket path holds at most 104 bytes** (`sun_path`), and the
  per-user `$TMPDIR` (`/private/var/folders/…/T/`) uses about half of that. A
  socket-binding daemon under a `tempfile` dir fails with "path must be shorter
  than SUN_LEN" (`kache daemon run` does). Root the fixture under `/tmp`, as
  `real_kache_worktree_restore` (`tools/test-toolkit`) does.
- **`getcwd` after the cwd is deleted** fails with `ENOENT`, but only after
  searching the parent's entries: about 2 s in general, and about 9 s when the
  deleted directory sat directly in the shared `$TMPDIR`
  (`/var/folders/…/T/`; 2 ms under `/private/tmp`, 70 µs inside an empty
  private parent). A test of an unreadable-cwd branch (for example sniff-cli's
  `relative_base_with_unreadable_cwd_fails`) should make only one lookup, and
  should create the directory to delete inside its own `TempDir`, removing
  only the child.

## File flushes cost ~25 ms each

On Apple platforms std's `File::sync_all` **and** `File::sync_data` call
`fcntl(F_FULLFSYNC)`, which also empties the drive's write cache: about 25 ms
per call here. The `worktree` recovery-store tests took 0.3–4 s each with
std's flushes and about 30 ms with plain `libc::fsync`. Plain `fsync` survives
a process or kernel crash, not a power loss; when the code claims only
process-crash durability, call `libc::fsync` under
`#[cfg(target_vendor = "apple")]` (`flush` in
`worktree/lib/src/remove/recovery/storage.rs`). Never call std's flush in a
per-batch loop on macOS without measuring it.

Concurrent processes' full flushes queue on the same drive cache. The
evidence-client `differential::` tests, which import real notes through the
pending store, spent most of their time in `F_FULLFSYNC` (seen as `__fcntl`
in `sample <pid>`): 4.4 s alone and about 6 s in the package run. A test whose
subject is not durability opens the store with
`PendingStore::open_unflushed` (`test-fixtures` feature) and takes under
2 s; do not serialize such tests with a nextest group instead.

## A binary's first run after any Cargo command costs ~0.6 s

Every `cargo build`/`cargo nextest run`, even one that compiles nothing,
re-creates each uplifted `target/debug/<bin>` as a new file (`stat -f %i`
shows a new inode). Debug binaries are ad-hoc linker-signed, and macOS checks
a new file's code signature on its first exec: about 0.6 s for the 49 MB
`ci-push` (11,968 page hashes), then 0.01 s per run. The time is spent
before `main`, so in-process timing never sees it, and `sample` shows it as
`_dyld_start`.

- A test run alone pays it inside its first spawn of that binary, so a
  single-test timing reads ~0.6 s high. Run the binary once first (`<bin>
  --help`), or compare the same test's later spawns.
- In a full run, the tests that spawn the binary first pay it together.
- It is not fixture state: a fresh `TMPDIR` or `HOME` does not trigger it.
- It grows with the binary. The 430 MB debug `claudine` took 4.4 s at its
  first `--version` (then 0.01 s) on bolt, so every `claudine-cli` test that
  spawned it first took 5.2-5.9 s, alone or in a run, and read as a slow test
  (2026-11-30). An archive extraction makes new files too, so CI pays it.
- The fix for a large binary is a macOS-only nextest setup script that runs
  it once before the tests (`claudine-first-exec` in `.config/nextest.toml`).
  Setup scripts get no `NEXTEST_BIN_EXE_*`, and `relative-to = "target"`
  misses a `--target <triple>` build (CI's), so the script finds the binary
  in the build output directory that `NEXTEST_DYLD_FALLBACK_LIBRARY_PATH`
  lists first (remapped to the extracted archive).

When `syspolicyd` is backlogged (seen 2026-11-23 at 140–170% CPU for
days), that first-exec check costs 25–30 s per test binary, and a nextest
run with hundreds of concurrent first execs times out wholesale: unrelated
0.01 s tests report `TIMEOUT [30s]`, and `sample <pid>` shows every one
parked at `_dyld_start`. It is not the tests. `cargo nextest list` does not
re-create the `target/debug/deps` test binaries, so warm them serially and
rerun: list the binaries with `cargo nextest list -p <pkg> --message-format
json` (`rust-suites.*.binary-path`), run each with `--list` once (about
3 min for 31 binaries), then the same `just test` passes at normal speed.

**First suspect the size of the executable's directory.** `syspolicyd` does
work proportional to it on every first exec. Measured 2026-12-24 with
1,744,408 entries in `target/debug/deps` (1,691,192 of them loose `.o` debug
files): the same freshly signed copy of `/usr/bin/true` started in 0.09 s from
an empty directory and in 68.84 s from `deps`, using 63 s of `syspolicyd` CPU.
Restarting `syspolicyd` does not help, and programs already waiting on the old
one never resume (end them and rerun). Repeat the two-directory comparison to
confirm, then build into a small directory (`CARGO_TARGET_DIR` on the same
volume). `split-debuginfo = "packed"` stops new loose `.o` files; it does not
remove old ones.

Nextest's own listing already runs every test binary once with no timeout,
so it absorbs the test binaries' first-exec cost: with four freshly
re-created binaries under a flood of 150 fresh execs, listing took 69 s and
every test then ran at normal speed (2026-11-27). Wholesale timeouts
therefore mean process start itself is stalled host-wide, typically while
several validations run at once. `.config/nextest.toml`'s `exec-preflight`
setup script (`scripts/exec-preflight.sh`) runs before the first test of
every macOS nextest run, and `scripts/ci/suite_runner.py` runs it before a
Python contract suite. It starts a fresh executable, reports a start of
2 s or more, writes a `sample` of a probe still waiting after 5 s to
`target/exec-stall/`, and refuses the run past 60 s before any test starts.
When it reports, read that run's slow tests as host waits and rerun once it
is quiet, one validation at a time.

Measured 2026-11-11. On this host `/usr/bin/git` is also Xcode's `xcrun`
launcher: about 12 ms a call against 5 ms for
`/Library/Developer/CommandLineTools/usr/bin/git`, which a fixture that
takes `git` from `PATH` pays on every call.

## Loopback connections

- **Connecting to a TCP port that is bound but not listening times out here**
  (`ETIMEDOUT`, error 60, after about 8 s); Linux refuses at once. A test that
  wants "connection refused" must connect to a closed port: bind a listener,
  read its address, and drop it before connecting, as
  `http_connection_failure_is_unreachable` in
  `claudine/lib/src/diagnostics/user_events/tests.rs` does.

## Process groups

- **One `kill(-pgid, SIGKILL)` can miss a child that is being forked.** XNU
  does not make `fork` atomic with a group signal, so the new child joins the
  group without the signal and survives. Repeat the group kill until it fails.
  A group that holds only zombies returns `EPERM` on macOS but `0` on Linux.
  So "repeat until it fails" ends on macOS and spins forever on Linux. This is
  why the shared owner in `sniff/lib/src/process/tree/unix.rs` repeats the
  kill only off Linux, with a time limit
  ([process trees](../../../sniff/docs/topics/process-trees.md)).
- The surviving child keeps whatever the group inherited. If it holds a
  test's stderr, nextest reports `LEAK-FAIL` after the test passed, even
  though every pid the test watched was reaped.

## Linux and Windows evidence from this host

"This host is macOS-only, so cross-platform runs are not possible" is wrong.

- **Real Linux runs:** Docker Desktop provides a `linux/arm64` kernel. Run
  `open -a Docker`, poll `docker info`, then run tests in a container. PTY
  L2 tests pass there too. podman's VM does not start on this host.
  - Copy the source rather than mounting the worktree, because a worktree's
    `.git` is a file that points outside the container. Use
    `rsync -a --exclude=target/ --exclude=.git --exclude=.gitnexus/`. The
    `.gitnexus/` store changes during indexing, so rsync exits 23 if you
    include it.
  - Put the source copy and the target dir under `$HOME`, for example
    `~/.cache/<scratch>/{src,target}`. Docker's file sharing rejects bind
    mounts from `/Volumes/…` with `mkdir …: read-only file system`, and a
    mount from `/Volumes/…` can also hang instead of failing, so copy helper
    scripts into the already-mounted directory (as
    `scripts/distribution/build.sh container` does). Mounts from
    `/private/tmp/…` worked on 2026-11-23: `build.sh container` ran the
    pinned Ubuntu image with its staging and output under `/tmp`, for both
    `linux/arm64` and emulated `linux/amd64`. The emulated `amd64` build of
    `bh` took about 13 minutes.
  - A file rewritten under the same name on a bind mount can reach the
    container stale and truncated to the old file's length. A headless
    Chromium `--dump-dom` of a regenerated page silently lacked its last
    50 KB, script included. Give each container run a freshly named copy.
  - For a Linux browser, `debian:bookworm-slim` plus
    `apt-get install --no-install-recommends chromium fonts-dejavu-core`
    runs `chromium --headless=new --no-sandbox --dump-dom`. Its
    `--virtual-time-budget` dumps before pending promises (font loads)
    settle unless a timer is pending, so keep a `setInterval` alive until
    the page's script finishes.
  - Keep `CARGO_TARGET_DIR` on a host mount (`-v …:/t -e CARGO_TARGET_DIR=/t`),
    because the VM overlay is small. A whole-package build OOM-kills the
    linker in the default VM, so use `--memory=7g`, `CARGO_BUILD_JOBS=2`, and
    targeted `--lib` / `--test <name>` runs.
  - Use `bash -c`, not `bash -lc`. A login shell resets `PATH` and drops
    `/usr/local/cargo/bin`, so `cargo` is "command not found", and a trailing
    pipe can still exit 0.
  - `rust:1` needs `libdbus-1-dev pkg-config` for `messenger --features desktop`,
    and `libasound2-dev` for anything that reaches Playa's `native-playback`
    (all of `claudine-cli`). It has no `cargo-nextest`; `cargo test --test <name>`
    avoids a slow install.
- **Linux Level 3 keyboard tests** that use `biscuit_test_harness::xvfb` (a
  private `Xvfb` plus kitty, with XTEST key presses) run in the same container
  and never touch the Mac's desktop. Add `xvfb kitty libgl1-mesa-dri`, plus
  `cargo-nextest` from `https://get.nexte.st/latest/linux-arm`. kitty works
  under Xvfb with software OpenGL and no window manager; `SetInputFocus` is
  enough to give it focus. Its "Failed to connect to DBUS" lines are harmless.
- **Windows compile evidence:** use the `x86_64-pc-windows-gnu` target. The
  details, and why msvc is not allowed, are in [windows.md](windows.md).
- **Behavioral Windows and WSL2 evidence:** use the build hosts
  ([build-hosts.md](build-hosts.md), [wsl.md](wsl.md)).
- **Copying a tree to a Linux host with `tar`:** this Mac's bsdtar adds an
  AppleDouble `._<name>` member beside every file that carries extended
  attributes (`com.apple.provenance` marks almost every file), and GNU tar
  on the far side extracts them as real files. A strict directory check then
  fails: a distribution bundle copied this way was refused for its
  `._assets`, `._bundle.json`, and so on. Pack with
  `COPYFILE_DISABLE=1 tar --no-xattrs -cf - …`.

## The `macos-latest` leg

`macos-latest` is the smallest hosted runner and the slowest leg, so tune any
concurrency cap for it, not for Linux. Level 3 focus-stealing tests do not run
on CI at all. See [ci-runners.md](ci-runners.md).

## Finding filesystem watchers

An open-file scan does not list FSEvents directory watches. A process running
a recursive `fs.watch` receives events, but `lsof -nP -a -p <pid> -Fftn` shows
no watched path. Apple's `FSEventStreamCopyPathsBeingWatched` covers only
streams that the caller owns; it is not a system-wide list. So an empty `lsof`
or vnode-descriptor scan does not prove that nothing watches a directory. A cwd
inside the directory shows that the directory is in use, not that it is
watched. See the [FSEvents guide](https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html)
and [Node's platform mapping](https://nodejs.org/api/fs.html#availability).

### Receiving FSEvents reliably

Measured with `fsevent-sys` 4.1 at latency 0:

- **Bursts drop events even when the handler never blocks.** 2,000-file
  bursts produced `MustScanSubDirs` "user dropped" events; 64–1,000 did not.
- **Delivery is not ordered against a marker.** `FSEventStreamFlushSync`
  alone is not a drain: it delivers only what fseventsd has already processed
  (1 of 50 write-then-flush rounds missed its write). One confirmed marker is
  not a drain either: under a 2,000-file burst fseventsd gave a few creations
  IDs after a later marker (about 1 drain in 15). `wt remove` repeats marker
  rounds (create a marker, flush until it arrives) until a round delivers no
  watched-path event, and treats anything later as arriving in a later drain
  (`wt remove`'s former watcher did this; it was removed 2026-10-23). A round
  costs ~11 ms idle, up to ~650 ms under suite load.
- **Wait without the blocking flush, but keep flushing.** `FlushSync` blocks
  for as long as fseventsd takes, so a wait cannot check a deadline or Ctrl-C
  while inside it. `FSEventStreamFlushAsync` returns at once and may be called
  from another thread than the run loop's. One async flush per marker round is
  not enough: the stream then holds the marker for its latency (0.1 s in
  `wt`), which made each round ~100 ms and the macOS observation tests about
  7x slower. Re-issue it every ~1 ms while waiting (`wt` does this in the
  wait's park step).
- **`FSEventStreamStart` returns before events are routed.** Confirm with one
  marker before relying on the stream.
- **Removing or renaming a directory replaces its pending child events** in
  the same batch, even at latency 0. Drain between changing a directory's
  children and renaming or removing it.
- **fseventsd serializes stream registration:** ~20 ms alone, up to 5 s each
  with ~15 test processes starting together. Run FSEvents tests in a nextest
  group with `max-threads = 1` (the repository had one, `fsevents-l1`, for
  `wt remove`'s former watcher). Events also lag 100–600 ms under load, past
  any fixed wait.
- **History flags are cumulative.** A created-then-deleted (or renamed) path
  can report `Create` with `Remove` or the rename flag. Match "the
  history includes the expected flag" plus the path's current state, never
  "every flag is expected".
- **Watches are path-based.** After a rename, the new name is unobserved until
  watched, so watch both names before the move. Avoid a recursive watch on a
  shared parent: every sibling's activity reaches the stream, and a busy
  sibling (a build) is enough to make FSEvents drop events.

### A stuck fseventsd delays every stream

Every FSEvents stream on the host goes through one fseventsd, so its health is
a host condition, not a repository defect. Two failure modes have been seen
with `wt remove`:

- **fseventsd stuck in its own path matching.** After 26 days of uptime, its
  notify thread was pinned at one full core in its path-matching loop while
  system-wide event volume was tiny (about 5 events a second; `sample`
  showed `strncmp` under a mutex). Events took more than 10 s to arrive
  (`wt remove`'s marker waits stalled), and quitting nine apps that watch
  files changed nothing. Overall CPU looked low, because the busy thread was
  a single efficiency-core thread, so nothing pointed at fseventsd. A
  restart brought it to 0.1 % CPU and same-second delivery.
- **A healthy fseventsd still drops under a fast deletion burst.** About
  6,600 to 7,000 deletions a second made FSEvents drop events (which flags
  fired was not recorded then; `FsEventsDropped` now keeps them). Drops are
  intermittent: a later 12-run comparison deleted at up to 11,000 entries a
  second with no drop, and draining more often than every 2,048 entries
  (`DEFAULT_DRAIN_EVERY`) only made deletion slower. No drain interval
  prevents a drop.

Diagnose by hand:

```bash
ps -o %cpu,etime -p "$(pgrep fseventsd)"   # CPU (lifetime average) and uptime
top -o cpu                                 # current CPU; or Activity Monitor
sudo sample fseventsd 5                    # optional: the hot thread's stack
```

High CPU alone does not establish the diagnosis; it needs slow delivery too
(for example a `delivery_stalled` loss in a `wt remove` report). An
administrator can restart it with `sudo killall fseventsd`; launchd restarts
it at once. **That is system-wide:** every FSEvents client (Spotlight, Time
Machine, editors, file watchers, build tools) may miss events from around the
restart or rescan. It is a manual troubleshooting step only: never script it,
never run it from a test or recipe, and never have `wt` do it. `wt remove`
no longer watches files, so its user docs no longer describe fseventsd.

### Reading other processes' descriptors and cwd

`sniff/lib/src/filesystem/query/macos.rs` implements this. Traps it handles:

- **Do not use the `libproc` crate.** `pids_by_path` is not recursive: it
  matches only an fd or cwd that is exactly the queried vnode. It silently
  ignores the `is_volume` and `exclude_event_only` flags, `pidcwd` is "not
  implemented for macos", and its `build.rs` needs libclang.
- **Use raw `libc` instead.** `proc_pidinfo(PROC_PIDLISTFDS)` plus
  `proc_pidfdinfo(PROC_PIDFDVNODEPATHINFO = 2)` gives each fd's canonical
  `/private/…` path, `vst_dev`, `vst_ino`, and `fi_openflags`.
  `PROC_PIDVNODEPATHINFO` gives the cwd. `libc` does not define
  `proc_fileinfo`, `vnode_fdinfowithpath`, or that constant, so define them
  locally.
- `PROC_PIDLISTFDS` fills only the buffer you pass and does not say when it was
  too small. Retry with a bigger buffer whenever the returned count equals the
  capacity. `pbi_nfiles` is the table capacity, not the number of open files.
- These calls return **0, not -1**, on failure and set `errno`. Zero `errno`
  before each call: a return of 0 with `errno` still 0 means an empty table.
- Another user's process fails every per-PID call with `EPERM`, while
  `proc_listpids` still lists it. Treat that as "not inspected", never as "no
  matches". `PROC_PIDTBSDINFO`, the only flavor with a start time, fails too,
  so such a process has no creation token.
- An `O_EVTONLY` open shows up (`fi_openflags = 0x8001`). It is a descriptor,
  not proof of an FSEvents subscription.
- `vst_dev` is `u32`, but `MetadataExt::dev()` sign-extends the `i32`
  `st_dev`. Compare with `vst_dev as i32 as u64`, or devices with the high bit
  set never match.

## Host conditions that look like repo failures

- **`just cross-check … --os macos` fails with `line N: just: command not
  found` after the archive builds (seen 2026-11-30 on `bolt`; fixed there on
  2026-12-07 by installing `just` into `~/.cargo/bin`).** The remote
  run is `bash -lc`, and `bolt`'s bash login profile puts `~/.cargo/bin` on
  `PATH` but not `/opt/homebrew/bin`, where `just` used to live. The clone is already
  checked out at the tested revision, so run the same tests there directly:
  `ssh -o BatchMode=yes bolt 'export PATH=/opt/homebrew/bin:$HOME/.cargo/bin:$PATH; cd ~/coding/<local host>--<worktree>/rusty-biscuit && cargo nextest run -p <pkg> --features … <filters>'`.
  On the same host, every `CliProcessFixture` spawn of `claudine context` or
  `claudine compose --dry-run` takes about 5 s, alone or in parallel
  (`context_command::*` too), while the same command outside the fixture
  takes 1 s. The cause is not diagnosed yet.
- **`just cross-check … --os macos` can wait forever on a dead connection**
  (seen 2026-12-26). Nothing follows the `== macos` line, and the host has
  neither the run's lock nor its `sshd-session`. The script's `ssh` sends no
  keep-alives, so a connection dropped between subnets goes unnoticed. The
  clone is already synced: run the tests in it with the command of the entry
  above plus `-o ServerAliveInterval=10`.
  The hang can also come **before** the sync: check `git log -1` in the clone first. If
  it is an older commit, take the hash from the banner (`as <hash>`), send
  `git bundle create` of `<base>..<ref to that hash>` with `scp`, and in the clone
  `git fetch` the bundle and `git checkout -f --detach FETCH_HEAD`. Look at the clone's
  `git diff` before that.
- **A Unix socket forgets its peer.** `peer_cred()` fails on macOS once the
  other end has hung up, while Linux still answers. Check it on a connection
  that is open at both ends.
- **Exec'ing a newly written script over SSH can stall forever (seen
  2026-12-01 on `bolt`).** A `#!/bin/sh` file created and `chmod +x`'d in the
  same SSH session never starts when run by path, in `$TMPDIR` or under
  `$HOME`, and still stalls on a second attempt; `/bin/sh <file>` runs it at
  once. A Python fixture that writes fake tools on `PATH` therefore hangs
  there, not fails. Inject a fake tool's reply in-process
  (`patch.object(module.subprocess, "run", …)`, as `scripts/test-sweep.py`'s
  `CargoMetadataShapeTests` does), or invoke the fake through its interpreter.
    - Re-checked 2026-12-02 on macOS 27.2.1: the file carries no extended
      attributes, and a copy cleared with `xattr -c` stalls the same way.
    - Every `scripts/test-sweep.py` class that puts stub tools on `PATH`
      (`DispatcherTests`, `WindowsDispatchTests`, `ScheduleTests`,
      `PreflightTests`) hangs there for this reason, so the whole suite does
      not finish. Run it with a wall-clock limit, and afterwards kill the
      stalled stubs left under `$TMPDIR/tmp*/bin/`: they outlive the run.
      They need `kill -9`, and `$TMPDIR` already ends in `/`, so match
      `pgrep -fl "${TMPDIR}tmp"` rather than `"$TMPDIR/tmp.*/bin/"`.
    - Re-checked 2026-12-02: it is not only fresh files. Any non-system
      script run by path from an SSH session stalled, in `/tmp`, `$TMPDIR`,
      and `$HOME`: a 10-minute-old tar-staged `scripts/sweep.sh`, a
      3-week-old `~/.local/bin` script, and `#!/bin/sh`,
      `#!/bin/bash`, or `#!/usr/bin/env bash` alike. System scripts
      (`/usr/bin/zless`) and `/bin/bash <file>` run at once. The stalled
      process has `/bin/bash` and dyld loaded but no descriptor open on
      the script. For `scripts/test-sweep.py`, run only the classes that
      need no stub on `PATH` there: `EstimateTests WorktreeScopeTests
      WorktreeListShapeTests CargoMetadataShapeTests EngineTests
      LauncherTests` (34 tests). A `ScheduleTests` case that drives the in-memory
      scheduler and starts no stub (`-k relative_launchd`, for example)
      also runs there.
- **A GUI backend over SSH has no window server.** A process started over
  SSH (a push or `just test-l2` on `BUILD_MACOS`) runs in launchd's
  `Background` session (`launchctl managername`); only the desktop login's
  `Aqua` session can open a window. `KittyInstance::can_launch()` checks for
  `Aqua`, so the private-Kitty tests skip there instead of failing with "the
  private kitty instance never answered on its socket". A `gh` login on
  that host is in the login keychain, which is locked to SSH sessions ("User
  interaction is not allowed"): a push from there needs `GH_TOKEN` in the
  push process's environment, passed on stdin, never written to the host.
- **`ld: library 'git2' not found` after `brew upgrade libgit2`.**
  `libgit2-sys` links Homebrew's library and records its versioned Cellar path
  in its build-script output. Builds made before the upgrade fail to link, and
  builds made after it link fine, so the failure looks specific to one change.
  Confirm with `grep link-search target/debug/build/libgit2-sys-*/output`.
  `cargo clean -p libgit2-sys` did not help. Prefix the command with
  `LIBGIT2_NO_PKG_CONFIG=1` to build the vendored libgit2, which takes a
  one-time C build. For a scoped local run, a process-local
  `LIBRARY_PATH=/opt/homebrew/opt/libgit2/lib` also links, once you confirm the
  library exists there.
- **`CDPATH` sends a relative `cd` into the main checkout.** Agent shells here
  inherit an exported `CDPATH` that lists the main checkout and does not start
  with `.`. From a linked worktree, `cd sniff` lands in the main checkout's
  `sniff/` and exits 0. Gates then test and lint the wrong tree and report
  green, and `sed -i` edits go to the wrong file. You can tell when the first
  log line names the main checkout or the test counts don't match the branch.
  Fixes:
  - In scripts, `unset CDPATH` (or use `env -u CDPATH`) and `cd` to absolute
    paths or `./area`. Log `pwd` first.
  - After any edit made through a relative `cd`, check
    `git -C <main checkout> status`.
  - An exported `CDPATH` also makes `cd` print the path, so `$(cd … && pwd)`
    captures it twice. Run Bash test scripts as `env -u CDPATH bash <script>`.
  - `CDPATH` also lists `~/coding/personal`, which holds unrelated
    repositories (for example `~/coding/personal/repo`). A scratch script
    that runs `cd repo` and then `git init`/`git add`/`git commit` there
    commits into a real repository of the user's; it has happened at least
    three times (2026-10-04, 2026-10-12, 2026-10-22). Build scratch
    fixtures under `mktemp -d` and `cd` to that absolute path.
  - In the agent's own shell `cd` may also be wrapped by zoxide (`zoxide: no
    match found` is the sign), which can jump to a remembered directory.
    Prefer absolute paths, `git -C`, and `--manifest-path` to `cd`.
- **Signing fails or opens pinentry because Claudine shadows `HOME`.** An agent
  session can inherit `HOME=~/.claudine` (Claudine's directory), while the
  OpenPGP keyring lives under the login home. Run commit, verify, and push with
  both `HOME=<login home>` and `GNUPGHOME=<login home>/.gnupg`. If a
  `gpg-agent` already started with the wrong home, kill it and relaunch it with
  both variables set; setting only one is not enough.
- **Kitty L2 runs need a normal, uncovered window.** A background instance
  with no remote control makes every `*_in_kitty` test skip. Minimized
  instances get panes only a few columns wide and give results that vary from
  run to run; such a run is no evidence either way. Hidden instances are never
  drawn (their screenshots are black) and delay OSC 10/11 and
  device-attribute replies until the program exits, which corrupts the next
  shell line. What works is a normal, unfocused instance per test with an
  exact cell size: `biscuit_test_harness::kitty::KittyInstance`
  (`biscuit-test-harness/src/kitty.rs`). It still renders nothing while
  another window covers it (`open -g` puts it behind the frontmost app). For
  real pixel evidence, grant Screen Recording and make sure nothing covers the
  window; the graph tests skip visibly otherwise. To stop an instance, use
  `kitty @ … action quit` with `confirm_os_window_close=0`; it ignores
  `SIGTERM`.
- **A shell prompt shows up in a captured L2 frame.** The WezTerm harness
  starts an interactive login shell. A first-run tool prompt (such as Atuin's)
  swallows the typed command, the `claudine_rc:` marker never appears, and the
  test times out with an empty program frame. This reproduces in isolation
  too. The tell is prompt text in the `plain:` block and no program output.
  Fix the tool's setup on the host instead of chasing the diff.
- **`tmux send-keys failed`, or WezTerm `attach/spawn`/`initial capture`
  timeouts that hit different tests each run.** Another harness on this host
  (another worktree's `just test-l2`, a pre-push hook, or anything else driving
  `wezterm cli`) is competing for the same sessions or mux. Check `ps` for
  `biscuit-harness-broker`, `nextest`, or `just ci-local`. When `wezterm cli
  list` stalls too, and `sample <gui-pid> 5` shows the GUI main thread in
  `GetPaneRenderChangesResponse`, you have hit the WezTerm client-turn limit.
  Ownership, throttling, and cleanup are covered in the `biscuit-test-harness`
  skill's `sharing-and-parallel-runs.md`. To reduce this host's load, use
  `BISCUIT_L2_THREADS=2`: it retains independent panes. A value of `1` selects
  shared-pane mode and changes test isolation; it is not just a concurrency
  limit. Claudine CLI's complete 289-case L2 suite passed with two workers
  and both tmux and WezTerm required after shared-pane runs timed out.
- **A serial tmux editor test hangs after a dry-run test.** With
  `BISCUIT_L2_THREADS=1`, the broker reuses a pane. The sequence
  `level2_dry_run_yaml_heading_structure_in_tmux` followed by
  `level2_tmux_edit_interactive_delivers_a_bullet_prompt_after_end_of_options`
  left the editor launcher echoed without its exit marker. The editor fixture
  now uses `TmuxHarness::new()` and `spawn_shell()` so its editor and provider
  inherit an independent TTY. The same two-test sequence then passes; do not
  increase its timeout to accommodate shared terminal state.
- **Terminal detection runs `defaults`.** On an iTerm2 host,
  `biscuit_terminal::Terminal::default()` runs `defaults read
  com.googlecode.iterm2 …` for font settings, once per process: a probe
  that spawns must be cached, because a renderer builds one `Terminal` per
  document (uncached, `font_size` took a render-heavy test from 0.5 s to
  11 s). It checks only `TERM_PROGRAM`, not whether there is a TTY. A test that shims `defaults` must match on argv.
  Don't add a TTY guard: glyph choice for redirected output depends on these
  queries.
- **Shell init can deadlock without a TTY.** Editors capture the environment by
  running `$SHELL -l -i -c '… --printenv'` through pipes. If shell init loads
  completions through process substitution, this hangs, and in Zed "no
  language server starts". Guard completion loading with
  `if [ -t 0 ] || [ -t 1 ]`. To diagnose, run `pgrep -fl printenv`, then
  `sample <pid>`, and look for `run_init_scripts`.
- **`#!/usr/bin/env bash` runs `/bin/bash` 3.2 on a stock Mac.** It has no
  `declare -A`, `mapfile`, `${v,,}`, or `${args[*]@Q}`. Under `set -u` it
  rejects an empty `"${arr[@]}"`; write `${arr[@]+"${arr[@]}"}`. Homebrew's
  Bash 5 hides the problem from whoever has it first on PATH. The cross-check
  shipping tests call `/bin/bash` explicitly.
- **Bash 3.2 keeps the backslashes of a quoted `${v//pat/rep}` replacement**
  (2026-12-02). `"${1//\'/\'\'}"` gives `'it''s'` on Bash 5 but `'it\'\'s'`
  on `/bin/bash`, so a shell or PowerShell quoter built that way sends a
  different command from a Mac. Put the quote characters in variables:
  `local sq="'" q="'\\''"; printf "'%s'" "${1//$sq/$q}"`. Linux Bash cannot
  reproduce it; `scripts/test-sweep.py` lints the sweep scripts for it.
- **System Python is 3.9.** CI Python helpers must run on 3.9 (no
  `TestCase.enterContext`; use `addCleanup`). An L1 fixture that narrows
  `PATH` to `<fixture>/bin:/usr/bin:/bin` also picks up that `python3`, so a
  script that needs `tomllib` fails only on macOS.
  `tools/test-toolkit/tests/common/kache.rs` links the host's `python3` into
  the fixture `bin/` for this reason.
- **`dyld: Library not loaded: @rpath/libLLVM.dylib` / `failed to invoke LLD:
  signal: 6` on a kache-wrapped link** (typically wasm, for example
  `just zed-wasm`). The prebuilt kache binary is signed with the hardened
  runtime, and dyld removes every `DYLD_*` variable from a hardened process,
  so rustup's `DYLD_FALLBACK_LIBRARY_PATH` never reaches `rust-lld`. The
  toolchain is fine. Re-sign kache ad hoc (`just install-kache` does this and
  checks it with `scripts/kache-host.sh probe-passthrough`). The `kache`
  skill's `installation.md` has the details. A fake wrapper in a fixture that
  models this stripping must `unset DYLD_FALLBACK_LIBRARY_PATH` explicitly,
  because a plain Bash passthrough can keep the variable on hosted macOS.
- **CoreAudio client setup lists the executable's directory.** The first
  `AudioObjectGetPropertyData*` call initializes the HAL, and
  `HALSystem::InitializeShell` calls `CFBundleGetMainBundle`, the same
  main-bundle directory scan as CoreText's below. With 803,121 entries in
  `target/debug/deps` (2026-11-16) that took a Sniff audio test 3.1 s alone
  (most of it kernel time in `__getdirentries64`) and 6 s in a package run;
  `CFProcessPath=/usr/bin/true` took it to 0.6-0.9 s. Sniff's live audio
  tests get the `coretext-small-bundle` setup script and also run one at a
  time in the `sniff-macos-coreaudio` group (sniff's `testing.md`). An
  earlier note blamed the seven third-party HAL plug-ins; a `sample` of the
  process does not support that.
- **CoreText's first font enumeration lists the executable's directory.**
  `CTFontCollection` (fontique's system-font scan, so every Mermaid
  measurement in `biscuit-visualized`) registers the main bundle's fonts, and
  for an unbundled executable the bundle is the directory the executable is
  in. A test binary's is `target/debug/deps`: 175,820 entries in this
  repository's shared target made that call 1.0-1.6 s per process (0.2 s for
  the same binary elsewhere), and the listings serialize, so 16 test processes
  together took about 11 s each. It scales with that directory, not with the
  code. `CFProcessPath=<a binary elsewhere>` proves it (2.4 s to 0.35 s); a
  `sample` of the process shows `_CFBundleReadDirectory` under
  `TLocalFontRegistry::RegisterBundleFonts`. An installed `wt` lists its
  own small directory, such as `~/.cargo/bin`.
  - Most of those entries are `*.rcgu.o` files: macOS keeps debug info in the
    object files (`split-debuginfo = "unpacked"`), and every incremental
    rebuild of a workspace crate leaves a new set beside the old. They are
    hours old, not weeks, so `just sweep`'s 14-day pass never reaches them;
    206,034 of 221,677 entries were such objects, 153,006 referenced by no
    executable (`nm -ap <exe> | grep ' OSO '` lists the ones a binary uses).
    Deleting the unreferenced ones halved `deps`, and the tests were still
    over budget, and the directory refills in hours. Don't treat cleanup as
    the fix.
  - The fix is per test: a nextest setup script that writes
    `CFProcessPath=/usr/bin/true` to `$NEXTEST_ENV` for the font-measuring
    tests (`.config/nextest.toml`, `coretext-small-bundle`, macOS hosts
    only). At 111,080 entries and load 46 it took the eleven `wt list`
    graph tests from 7.8-15 s each to 1.0-2.5 s, all running together. A
    package with font-measuring tests that overrun on macOS adds its tests
    to that script's filter.
  - The script leaves out `browser_` tests because they launch Chrome, so a
    browser test that measures fonts in-process still pays the full scan.
    At 1,220,311 `deps` entries (2026-11-07),
    `darkmatter`'s `browser_embedded_mermaid_font_draws_every_label` spent
    35 s in its Rust render alone and timed out at nextest's 30 s. Run
    outside nextest it passes in about 42 s. A timeout there says how big
    `target/debug/deps` is, not that the code regressed.
- **A debug test binary's HTTPS request stalls 10–40 s in certificate
  verification.** On 2026-11-23, sniff's live WAN-IP lookup took 12–39 s in a
  `target/debug` test binary, while the installed release `sniff network`
  finished in 0.1 s and `curl` reached both endpoints in about 60 ms. A
  `sample` of the stalled process showed the time inside
  `rustls_platform_verifier`'s Apple verifier (`SecTrust` evaluation). That
  call runs synchronously inside the TLS handshake, so reqwest's
  `timeout(2 s)` cannot interrupt it. Keep live HTTPS out of L1, and use a
  local `http://` fake (wiremock) or a seeded cache there. A `real_` test
  that makes a live HTTPS request can hit nextest's 30 s timeout on this
  host, and that does not mean the code regressed.
- **L1 timeouts when heavy jobs run at the same time.** Sniff's CoreAudio and
  network-interface probes, and tree-hugger's corpus tests, can exceed the
  30 s L1 budget when they run beside Clippy, other compiles, or other suites
  at default concurrency. If unrelated tests slow down together, finish the
  competing work and rerun with bounded workers (`--test-threads 4`) before
  you change timeouts or suspect a code defect.

## `CDPATH` redirects a relative `cd`

The dev Mac's shell sets `CDPATH` to the workspace and `~/coding/*` folders, with no
`.` entry, and the Bash tool inherits it. So `mkdir repo; cd repo` in a scratch folder
lands in `~/coding/personal/repo` when that exists, and whatever follows runs there:
on 2026-11-06 a probe's `git init` re-initialized that unrelated repository (harmless,
but it rewrote `.git/config` and added a sample hook). The tell is `cd` printing a
path. In a scratch script, use absolute paths, `git -C /abs/path`, or `cd ./repo`,
which `CDPATH` never rewrites. In a worktree it also leaves the worktree: on
2026-11-08 `cd darkmatter` issued from inside `<worktree>/darkmatter` landed in the
main checkout's `darkmatter/`, so a `just test` there tested the wrong tree and
passed. Check the test count, or `pwd`, before trusting a gate. The shell's aliases differ too: `c`, for one, is an
alias, so a script that defines helper functions runs under `/bin/bash`.

## Diagnosing a slow host

- **Compare load average with idle CPU:** `sysctl -n vm.loadavg` and
  `top -l 1 -n 0 | grep 'CPU usage'`. High load with idle CPU means threads
  are blocked, not that the CPU is short. The usual cause is a hung network
  mount: an SMB automount over a WAN never fails cleanly, and every `/Volumes`
  listing gets stuck on it. Quit the automounter before `umount`, or the share
  mounts again within seconds.
- `ps -o %cpu` is a decaying average. Use `top -l N` and read the second or a
  later sample. In `sample` output, count the leading sample counts, not the
  stack lines.
- After an OS upgrade, third-party menu-bar and window overlays are the first
  suspects for WindowServer load.

## A copied system binary must stay re-signed in fixtures

`scripts/kache-host.sh`'s passthrough probe copies `/usr/bin/printenv` and
re-signs it ad hoc (`codesign --force -s -`, about 0.1–0.2 s) before running
it. Making the kache fixture's fake `codesign` skip that re-sign looked like
free time, but every parallel run of `kache_host_contracts` then hung: the
fixture's freshly written scripts sat at 0% CPU in `/usr/bin/env bash
<script>` until nextest's 30 s timeout, while each test still passed alone.
The cause was not isolated (a stalled code-signing check on new files is the
likely one). Keep the real re-sign in fixtures that execute the copy.
Observed 2026-11-12.

## Shared-cache dylibs

Some system dylibs exist only in dyld's shared cache, so a missing
`/usr/lib/*.dylib` file does not mean the dependency is missing. Use
`otool -L` for an emitted binary's dependencies and `dyld_info -uuid
<install-name>` for cached libraries. `dyld_info -linked_dylibs` marks some
imports as `weak-link`, meaning dyld allows them to be absent (libobjc's
`libobjc-env.dylib`, for example). Follow only the required dependencies, or
valid programs get rejected.

A workspace `dylib` that Cargo builds has an absolute install name
(`LC_ID_DYLIB`, shown by `otool -D`) inside the producer's
`target/<triple>/debug/deps/`, and every binary linking it records that path.
Archived and extracted elsewhere, the path names nothing, though the library
loads at run time. `ci-build`'s runtime inspection
(`scripts/ci-build-runtime.rs`) therefore counts a linked name as bundled
when a shipped payload declares that install name. It does not count a
basename match, and it still refuses a missing library the archive does not
ship. Before this, `ci-build verify` refused any archive whose producer target
was absent with `build-runtime-incompatible: missing runtime dependency …`.
Observed 2026-11-21.

## Audio fixture discovery outside PATH

Sniff's program discovery looks in macOS application bundles after PATH. So a
private PATH that holds only fake players does not prove that the discovered
player list holds only fixtures. Playa launches players by bare name, so a
bundle outside PATH causes a spawn error instead of launching. For controlled
fallback tests, keep a recording player that supports volume in PATH. Test
that incapable players are rejected when the command is built.

## Proving a call was eliminated

To show that a walk, scan, or launch was removed, count calls with an lldb
breakpoint on the test binary. This needs no root and no instrumentation:

```bash
xcrun lldb --batch \
  -o "breakpoint set -r '<function>' --auto-continue true" \
  -o "process launch -- <filter> --test-threads=1" \
  -o "breakpoint list" -- target/debug/deps/<test-binary>
```

Count only the location whose `where` is the bare function in its own file. A
regex breakpoint also matches generic and closure instantiations. Strip ANSI
codes before you match libtest output. lldb refuses Apple-signed platform
binaries but attaches to ones you built. Pick the binary with the same `-p`
selection the recipe uses; feature unification can otherwise give you a
different artifact.

## Zellij in tests: long `$TMPDIR` rejects every session name

Zellij 0.45.1 on macOS derives its socket directory from `$TMPDIR`
(`/var/folders/…/T/zellij-<uid>/…`) and then rejects any `--session` name
with "session name must be less than 0 characters" (measured 2026-10-21).
Give a test session a short `ZELLIJ_SOCKET_DIR` (a temp dir under `/tmp`),
and pass the same variable to `kill-session` and `delete-session`. A fresh
socket directory also means first-run state, so Zellij shows its "About
Zellij" tips popup over the pane; start it with a `--config` file holding
`show_startup_tips false` and `show_release_notes false`. See
`biscuit-terminal/lib/tests/level2/level2_graphics_probe_wezterm.rs`.

## Sweep reports and shared APFS capacity

`diskutil info -plist DEVICE` exposes `APFSContainerReference`. Use `df -P PATH`
to resolve a checkout directory to its device before calling `diskutil`. Volumes such as
`/` and `/Volumes/coding` on the macOS build host can have different device
IDs while reporting the same capacity and availability from one APFS
container. Count that capacity once when projecting post-sweep free space.

Over SSH on `bolt`, one `diskutil info -plist` call took about 27 s
(2026-12-01). The sweep preview calls it once per newly seen volume, so a
fixture that reaches `apfs_container` without patching it spends most of its
time there; patch it everywhere except the test that is about APFS rows. The
first run of freshly extracted scripts on that host also took 51 s, and the
same run was fast afterwards, so read staged files once before timing a run.

`launchd` accepts a relative `StandardOutPath` and opens it under the job's
`WorkingDirectory`, while `launchctl print` preserves the relative spelling.
A status reader must supply that base rather than opening the path from its
own launch directory. Verified 2026-12-02 with temporary agents in `gui/501`:
both absolute and relative output paths wrote the expected file and exited 0.
