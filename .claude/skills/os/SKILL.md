---
name: os
description: |-
  Non-obvious, repo-specific operating-system knowledge for rusty-biscuit:
  which hosts can produce macOS, Linux, native-Windows, and WSL2 evidence and
  how to reach them; how the WSL2 CI leg runs and how to reproduce it; Windows
  path, process, and console traps; Linux and macOS host traps; hosted runner
  differences and per-OS evidence reuse. Load before claiming an OS cannot be
  tested from here, before touching `#[cfg(windows)]` or path-comparison code,
  before tuning or comparing CI legs, and whenever a test is red on exactly
  one environment.
---

# OS Matters

Every package must compile and behave on macOS, Linux, native Windows, and
WSL2. This skill records what is *not* obvious about doing that from this
repository: where each OS can be exercised, the traps each OS sets, and how to
work with them. Generic Rust portability
guidance lives in `prompts/cross-platform.md`; the `wsl` skill covers
configuring WSL itself; the `rust-testing` skill owns test design.

## Where each OS can be exercised

Build hosts are declared by environment variables (`BUILD_LINUX`, `BUILD_WIN`,
`BUILD_WSL`, `BUILD_MACOS`), each an SSH destination. A set variable means the
host is available from this machine; unset means no destination is configured
for the runner. If the user says a rig is available, inspect the SSH config
for its documented OS role, verify connectivity, and supply the matching
`BUILD_*` value for that invocation. Never hardcode an
alias; check `env | grep '^BUILD_'` first and report which hosts you had.

| Need | Use | Detail |
|---|---|---|
| Real Linux run | `$BUILD_LINUX` via `just cross-check <pkg> --os linux`, or Docker Desktop on a macOS host | [build-hosts.md](build-hosts.md), [macos.md](macos.md) |
| Native Windows run | `$BUILD_WIN` via `just cross-check <pkg> --os windows` (archive), or with `--mode native` for the native recipes; either can prove `windows-latest` | [build-hosts.md](build-hosts.md), [ci-evidence.md](ci-evidence.md#rig-legs-just-cross-check) |
| WSL2 run, exactly as CI does it | `$BUILD_WSL` via `just cross-check <pkg> --os wsl` (nextest archive, builder target dir hidden) | [wsl.md](wsl.md) |
| Another macOS | `$BUILD_MACOS` (reserved; no recipe consumes it yet) | [build-hosts.md](build-hosts.md) |
| Windows compile evidence only | `cargo check --target x86_64-pc-windows-gnu` (never msvc from macOS); an isolated probe crate for `#[cfg(windows)]` code | [windows.md](windows.md#compile-evidence-from-macos) |
| Authoritative proof | Hosted CI (`ubuntu-latest`, `macos-latest`, `windows-latest`, `wsl2-ubuntu`) | [ci-runners.md](ci-runners.md), `.github/ci/README.md`, `.github/ci/environments.json` |

CI is the final proof, not the discovery loop. Surface an OS's exact failure
on the matching host first, then push once. Before pushing, read
[ci-evidence.md](ci-evidence.md) for which receipt satisfies which
environment's cell and how to record an execution ban.

## Red on one environment only: start here

| Symptom | Likely cause | Read |
|---|---|---|
| Hook fixture red only on Ubuntu | missing local git identity, inherited default branch, or `gh` already in `/usr/bin` | [linux.md](linux.md#hook-fixtures-red-only-on-ubuntu) |
| L2 timeout only on Ubuntu, green on the macOS host | depth-1 CI checkout meets git-history code | [linux.md](linux.md#shallow-checkouts-l2-red-only-on-ubuntu-a-timeout) |
| Terminal snapshot red on `build-win-native` with only its SGR color missing, green on the macOS host | not Windows: the render read ambient color and the macOS shell exports `COLORTERM`. Reproduce with `env -u COLORTERM`; pin the depth in the test (`DarkmatterPage::with_color_depth`) | this row |
| A help or usage assertion red only on native Windows: got `Usage: claudine.exe mcp …` where `Usage: claudine mcp …` was expected | clap fills `bin_name` from argv[0]'s file name when it is unset, so a parsed `--help` or usage error carries `.exe`; help rendered without argv (`Command::render_help`) does not. Set `bin_name` on the root `#[command(...)]` so every path agrees (claudine and sniff do); a Unix-only test (`PermissionsExt`, `#[cfg(unix)]`) asserting the same line never surfaces it | this row |
| Linux and WSL red, macOS and Windows green, only an order differs | ext4 `read_dir` hash order | [linux.md](linux.md#read_dir-order-red-on-linux-and-wsl-green-on-macos-and-windows) |
| ASCII `>` where `▶` was expected, only on `BUILD_LINUX` | `LANG=C` in that host's shells | [linux.md](linux.md#langc-on-the-build_linux-host-ascii-where-a-glyph-was-expected) |
| A substring count in rendered output red on Linux | temp-path length changes where text wraps | [linux.md](linux.md#temp-path-length-changes-word-wrapping) |
| A test hangs to its timeout on Debian/Ubuntu/WSL2 only when run from a terminal, a `set -m` shell fixture | `/bin/sh` is dash, whose job control stops itself in a background process group | [linux.md](linux.md#binsh-is-dash-set--m-hangs-or-silently-does-nothing) |
| A `SIGINT`-then-grace stop of an `sh -c` command takes the whole grace period on Linux/WSL2 only | dash defers a PID-targeted `SIGINT` until its foreground child exits | [linux.md](linux.md#binsh-is-dash-set--m-hangs-or-silently-does-nothing) |
| An owned interactive child (editor, lifecycle shell) hangs stopped on macOS/Linux/WSL2 only when run from a terminal, or a typed Ctrl-C reaches the host instead of it | a fresh process group is a background group: the terminal stops it on read (`SIGTTIN`) and sends Ctrl-C to the foreground group; spawn it under `sniff::process::ForegroundHandoff`, never a hand-written `tcsetpgrp` hook (Windows has no foreground group; its guard is inactive) | [process trees](../../../sniff/docs/topics/process-trees.md#handing-the-terminal-to-an-interactive-child) |
| A process count too high on Linux or WSL | `sysinfo` lists threads as processes | [linux.md](linux.md#sysinfo-lists-threads-as-processes) |
| Red only on `wsl2-ubuntu` | the guest runs an archive built on `ubuntu-latest`; builder paths baked in at compile time (`env!("CARGO_BIN_EXE_*")`, `CARGO_MANIFEST_DIR` fixtures, toolchain lookups; fix binaries with `biscuit_test_harness::bin_exe!`) | [wsl.md](wsl.md) |
| Red only in an archive run (WSL2, or `just cross-check --os windows`), "could not resolve `../../…`" | an extracted archive has no `.git`, so `build_resolution_context` makes the request directory the tree root and a snapshot built at a package refuses a fixture's `..` climb; anchor it at the run-time repository root (`manifest_dir!()`'s ancestor), never `env!("CARGO_MANIFEST_DIR")` | [wsl.md](wsl.md) |
| Every WSL2 cell red at "Verify the build in the guest", `GLIBC_2.xx not found` | GitHub moved `ubuntu-latest` to a newer Ubuntu than the guest | [wsl.md](wsl.md) |
| WSL guest red at provisioning with a 403 | anonymous GitHub API rate limit | [wsl.md](wsl.md) |
| WSL guest "lost communication with the server", killed with no log | the runner agent died during provisioning | [wsl.md](wsl.md) |
| Red only on `windows-latest`, a path in the message | 8.3 short-name TEMP (`RUNNER~1`) or verbatim `\\?\` spelling | [windows-paths.md](windows-paths.md) |
| A test building a throwaway repository with `git fast-import` (or `update-index`) red only on native Windows, "invalid path" or a bare failed status | Git for Windows defaults `core.protectNTFS=true` and refuses tree names NTFS cannot hold (`\`, `"`, `:`, trailing dot or space) even with no checkout; pass `-c core.protectNTFS=false` for repositories that never check out. That is not enough for `:` under `fast-import` (`invalid path 'a:b'` with the flag set, 2026-11); write those trees with `git hash-object -w --literally -t tree --stdin` and `commit-tree` instead (`literal_commit` in `change-detection/lib/tests/l1/capture.rs`) | this row |
| A byte-exact fixture (a digest-bound report, a CR-bearing loader input) red on Windows and in CI, green in the macOS working tree | `* text=auto eol=lf` normalized its CRLF when it was committed, so every checkout, `cross-check`'s tested tree included, gets LF bytes; give it a `-text` rule in `.gitattributes`, then `touch` it so Git rehashes and stages the raw bytes (`git ls-files --eol` shows `i/lf w/crlf` before the fix) | this row |
| A symlink test red only on Windows | `/` in a relative target, or `..` read by name | [windows-paths.md](windows-paths.md) |
| `wt remove` exits 3 on Windows naming `SearchProtocolHost.exe` | Windows Search held a file through the usage check's one 500 ms recheck (holds measured at ≤ 17 ms), or the first check also found another holder | [windows.md](windows.md#transient-system-holders-and-wt-remove) |
| A shell test red only on native Windows, a recorded argument is `''` where `""` (empty) was expected | exact-approved bytes run under `cmd.exe` on native Windows, which has no single quotes; author the empty word as `""` there | [windows.md](windows.md#environment-and-processes) |
| `clippy -D warnings` red only on Windows (`result_large_err`, `set_readonly(false)`, dead test helpers) | `PathBuf` is 8 bytes wider; `#[cfg(unix)]`-only callers; CI lints on Windows only after the merge | [windows.md](windows.md#clippy-findings-only-windows-produces) |
| Red only on native Windows, a schema `file` value shown with `\` or as a native absolute path where `/` or a checkout-relative path was expected (or the reverse) | a resolved `file`/`file(eager)` value's visible text is its repository-relative, `/`-separated spelling inside the launch checkout and an absolute path outside it, with `/` wherever that preserves the name (drive-letter paths too); only a name that `/` would change keeps a native spelling. `absolute(spec)` and other file operands still return the **native** absolute path. Expect `sub/mod.md` or `C:/…/mod.md` for the value, and the native path (normalize a fixture's `join("a/b")` through `components()`) only for `absolute()`; a schema verdict naming a bound file's operand shows its `biscuit_file::faithful_path_text` (`C:/…`), so build that expectation with the same function | `darkmatter/docs/inline/schema-validation.md` |
| Red only on native Windows, a test looks for a path in a user-event message and the output shows it with `/` | template-written messages and their `detail` path facts spell paths with forward slashes on every OS; build the expected text with `biscuit_file::to_forward_slash_string(path)`, never `path.display()` | this row |
| Red only on `windows-latest`, elapsed time equals some child's timeout | handle inheritance keeps pipes open | [windows.md](windows.md#environment-and-processes) |
| Windows cell red although every test passed, `UnicodeEncodeError` in the last step | Python's piped stdout is cp1252; workflows must set `PYTHONUTF8=1` | [windows.md](windows.md#environment-and-processes) |
| Native-Windows L2 red: `C:Users…: No such file`, `md.exe: command not found`, "no such pane", or tests timing out only when run in parallel | an unquoted or backslashed path typed into the Cygwin bash pane; `kill -0` reading Cygwin pids so the stale-pane sweep killed live panes; superlinear Cygwin readline echo on long lines (the harness runs bash `--noediting`) | [windows.md](windows.md#environment-and-processes) |
| A native-Windows harness test hangs to its timeout while capturing, or the developer's WezTerm `sock` no longer reaches their GUI's mux | a `wezterm cli` client without `--no-auto-start` started a mux server that held the client's pipes and took the default socket | [windows.md](windows.md#environment-and-processes) |
| A push from native Windows refused for Python, or a `ci-push-review-*` directory left in `%TEMP%` | `ci-push` probes `python3`, `py -3`, `python` (3.10+) and skips stubs; a force-killed run cleans nothing | [windows.md](windows.md#pushing-from-native-windows) |
| Red on Windows only when the agent ran it, a git child exiting `0xC0000005` with empty stderr | the run descended from Git Bash (the agent's Bash tool); rerun from PowerShell | [windows.md](windows.md#environment-and-processes) |
| A test sets an empty variable (`RUSTC_WRAPPER=""`) to switch something off, and on native Windows it is still on (`kache.exe` in a process trace) | Cygwin bash drops empty variables when it starts a native program (MSYS keeps them); put the override in the fixture's `.cargo/config.toml` | [windows.md](windows.md#environment-and-processes) |
| Python-gated test passes almost instantly on BUILD_WIN over SSH, nothing ran | `python3`/`python` resolve to WindowsApps aliases; prepend the real interpreter on a process-scoped `PATH` | [windows.md](windows.md#environment-and-processes) |
| Red only on Windows, "still checking" or another wait expiring, many small git commands in `GIT_TRACE` | every git process is expensive on Windows; read metadata in-process instead of raising the wait | [windows.md](windows.md#environment-and-processes) |
| An L1 test driving Python helpers is over 5 s only on native Windows, though each helper looks cheap | every helper start recompiles its imports without `__pycache__`, `platform` runs WMI, and each `git` child costs ~20–30 ms; count processes, batch `git` reads | [windows.md](windows.md#environment-and-processes) |
| `line N: C:\…\x.exe: command not found` from a Bash script on native Windows, though the file exists | Bash runs a command word as a path only when it contains `/`; spell the executable `C:/…/x.exe` | [windows.md](windows.md#environment-and-processes) |
| A whole test module is slow only on native Windows (0.2 s alone, then queued 0.2 s apart to 5–6 s in a run) while its bodies take milliseconds | Defender holds a process whose command line contains `append:`, one at a time; nextest names the test there. Rename the module | [windows.md](windows.md#environment-and-processes) |
| A Windows test spends about 0.3 s at each stub program's first run | Defender scans every freshly copied `.exe`; hard-link the names to one file | [windows.md](windows.md#environment-and-processes) |
| Exit 139 with empty output from a tool inside a Git Bash recipe on native Windows, only under parallel load | a Cygwin program (`C:\cygwin64\bin\jq.exe`) run by MSYS bash; keep Cygwin directories off the fixture `PATH` | [windows.md](windows.md#environment-and-processes) |
| A checkout read back as `\r\n` only on native Windows, though the fixture's `git` calls pass `-c core.autocrlf=false` | Git for Windows' system `autocrlf=true` reaches production Git calls; persist it in the fixture's `.git/config` | [windows.md](windows.md#environment-and-processes) |
| A Windows process trace shows `git --exec-path` or `git config -lz --show-origin` and a `conhost.exe` once per process that uses `gix`; a test 2–3× slower in the full `build-win-native` run than alone | gix-path asks Git for its install location unless `EXEPATH` is set; Defender takes about a quarter of the CPU in a full run there (CI disables it) | [windows.md](windows.md#environment-and-processes) |
| A CLI L1 test's `::shell touch …` (or another POSIX tool) is "not found" only on native Windows, while an in-process lib test with the same command passes | the CLI fixture's minimal `PATH` is its `bin` plus `System32`, so it has no POSIX tools; in-process tests inherit the rig's full `PATH` (Git's `usr\bin`). Copy `darkmatter-argv-recorder` into the fixture `bin` and whitelist it | [windows.md](windows.md#environment-and-processes) |
| `just init` on native Windows looks for `cc`/`apt-get`, or a recipe says `unrecognized host OS 'Windows_NT'` | a WinGet/uutils (or scoop, Cargo-installed) coreutils shadows the shell's own `/usr/bin`; recipes rely on `just/shell.just` and on scripts appending, never prepending, tool-manager directories | [windows.md](windows.md#posix-tools-shadowed-on-path-inside-recipes) |
| A deep-recursion test aborts with `0xc00000fd` only on native Windows, green on macOS | debug MSVC frames are larger than macOS arm64 frames on the same 2 MiB test thread; measure per-level stack and shrink the recursive frames | [windows.md](windows.md#environment-and-processes) |
| A test expecting a refused loopback connect gets a timeout on native Windows only | Windows retries the SYN for about 2 s before refusing a closed port | [windows.md](windows.md#a-refused-loopback-connect-takes-about-2-seconds) |
| A test that routes HTTPS through `http://127.0.0.1:0` to fail fast takes exactly the client's timeout (10 s) on WSL2 only | mirrored networking with the Hyper-V firewall drops a SYN to a closed IPv4 loopback port; serve an accept-and-close listener instead | [wsl.md](wsl.md#a-closed-loopback-port-never-refuses) |
| Red only on `windows-latest` with an empty failure message | a std handle redirected to `CONOUT$` | [windows-console.md](windows-console.md#attaching-a-console-inside-a-nextest-process) |
| Kitty or Sixel output vanishes only when the Windows program runs over SSH; iTerm2 images and OSC 8 links arrive | the OpenSSH session's system conhost removes APC and DCS and passes OSC | [windows-console.md](windows-console.md#escape-sequences-through-the-windows-openssh-server) |
| macOS watcher receives events but its target is absent from `lsof` | FSEvents directory watches do not require an open descriptor naming the target | [macos.md](macos.md#finding-filesystem-watchers) |
| `ErrorKind::NotFound` check misses on Windows only; message shows `os error -2147024894` | a `windows` crate error converted with `io::Error::from` keeps the HRESULT | [windows.md](windows.md#environment-and-processes) |
| A Windows test red only when started from native PowerShell, green through `just` or `cross-check`, "is owned by S-1-5-32-544, not this user" | the elevated SSH token makes `Administrators` the owner of new files; Cygwin `bash` (the recipes) resets that to the user. Set the owner at creation | [windows.md](windows.md#inspecting-another-processs-handles) |
| A per-handle file query hangs only on Windows; `CancelSynchronousIo` returns 1168 | the handle's owner has synchronous I/O pending on that file object | [windows.md](windows.md#inspecting-another-processs-handles) |
| A test aborts with `0xc0000409`, empty stderr, only on native Windows and only under parallel load | aws-lc's CPU-jitter RNG seeding calls `abort()` on its first random bytes (any aws-lc user, so every reqwest/rustls TLS test); not reqwest's TLS path | [windows.md](windows.md#aws-lc-aborting-the-process-on-its-first-random-bytes-under-load) |
| A Windows process-module scan takes most of a second, or a hard-linked DLL is missed | `GetModuleFileNameExW` walks the loader list per module; the kernel's mapped name names the first-mapped hard link | [windows.md](windows.md#reading-another-processs-loaded-modules) |
| Need "which processes hold this path" on Windows without the per-handle hang | ask from the file side with `FileProcessIdsUsingFileInformation` | [windows.md](windows.md#asking-which-processes-have-a-path-open) |
| An exclusive create (`OpenOptions::create_new`) on a name a **directory** holds fails with `PermissionDenied` (os error 5) on Windows only, not `AlreadyExists` | `CREATE_NEW` on an existing directory reports access denied; after any create error, `symlink_metadata` decides whether an entry already holds the name (`darkmatter/lib/src/effects/fs_write.rs::create_new_guarded`) | this row |
| A lifecycle `edit` on Windows fails "editor workflow failed during contain the editor's process tree", cancels the run on a Ctrl-C meant for a terminal editor, or does not find a `.cmd` editor | the editor starts suspended and is assigned to its Job before it runs, so nothing escapes, and a failed assignment fails the edit ([process trees](../../../sniff/docs/topics/process-trees.md)); a terminal editor shares the host's console, so Ctrl-C interrupts the host too; `.cmd` shims launch only through the `find_program` path | [windows.md](windows.md#environment-and-processes) |
| A sequence shell command fails only on macOS with `internal/bug` `shell_not_pre_approved`, or "first appeared after sequence approval closed", and approval and run name one file as `/private/var/…` and `/var/…` | the process starts in getcwd's real path (`/private/var`) while the test opens the document as `/var`; a preparation that resolved the document from the launch context (`CallerInputLayers::apply_to` installs it) selected the file through the other spelling than the run's own. Resolve the document from its source context (`PrepareOptions::resolving_document_from`); reproduce on Linux by opening the document through a symlink to the checkout (`with_file_provenance::file_value_a_nested_calls_whole_value_with_runs_the_approved_bytes_through_an_aliased_checkout`), and build an exact rule from the spelling the run opened, never `canonicalize` | this row |
| A case-only rename (`Action.yaml` for `action.yaml`) is kept by one step and deleted by the next, only on macOS or native Windows | APFS (macOS default) and NTFS (the `C:` temp on `build-win`) open the other case's spelling, so a filesystem lookup and a string comparison disagree about one entry. Decide by entry: `sniff::filesystem::query::FileIdentity::of_path(path, false)` (no-follow), plus a listing check so two hard links stay two entries (`composition/registration.rs::one_entry`). Tests probe the temp volume at run time and assert each branch (`registration/repair_tests.rs::case_insensitive`); Linux's ext4 only proves the case-sensitive control | this row |
| Red only in an archive run (`just cross-check`, WSL2, CI), "create … : The system cannot find the path specified" under `target\…\tmp` | `env!("CARGO_TARGET_TMPDIR")` is fixed at compile time and does not exist on the host that runs the archive; use the system temp directory | this row |
| A directory rename fails with `ERROR_ACCESS_DENIED` on Windows only, and permissions look fine | something holds a file, subdirectory, or cwd inside it; the code is the same as an ACL denial | [windows.md](windows.md#current-directory-locks) |
| A directory rename fails with 5 now and then on Windows while a watcher runs, and the file-side holder query finds nobody | the watcher itself opened (even only stat'ed) an entry inside the tree; take entry types from the notification | [windows.md](windows.md#directory-change-notifications) |
| A Windows watcher test passes on `C:` but misses a directory removal or sees a rename as remove-plus-modify on `B:` | ReFS reports neither a POSIX-semantics directory delete nor a replacing rename the way NTFS does; temp is NTFS on `build-win-native` | [windows.md](windows.md#directory-change-notifications) |
| A file watcher misses events, or loses them silently, after a rename or a burst | a path-tracking wrapper drops a renamed inotify watch that the kernel keeps; Windows overflow is silent; FSEvents drops bursts, reorders, needs a marker plus flush to drain, and hides child events behind a directory's rename | [linux.md](linux.md#inotify-watches-follow-inodes-new-directories-are-not-watched), [windows.md](windows.md#directory-change-notifications), [macos.md](macos.md#receiving-fsevents-reliably) |
| macOS FSEvents delivery takes seconds although the host looks idle | a long-running fseventsd pinned on one efficiency core; restarting it is manual and system-wide | [macos.md](macos.md#a-stuck-fseventsd-delays-every-stream) |
| `renameat2(RENAME_NOREPLACE)` gives `EINVAL` under WSL | drvfs (`/mnt/<drive>`) does not support the flag | [wsl.md](wsl.md#drvfs-volumes-reject-rename_noreplace-and-ignore-mode-bits-inotify-instances-are-scarce) |
| An owner-only permission check fails under WSL with "other users can access it", and `chmod` does not help | drvfs (`/mnt/<drive>`) reports every entry as `0o777` and ignores `chmod` | [wsl.md](wsl.md#drvfs-volumes-reject-rename_noreplace-and-ignore-mode-bits-inotify-instances-are-scarce) |
| `/proc` fd scan finds nothing for a process you know holds files | `procfs` skips per-fd `EACCES`, or `sdev` was compared without decoding | [linux.md](linux.md#reading-proc-for-another-processs-descriptors) |
| A test that spawns a crate binary is ~0.6 s slower alone on macOS than its push or helper work explains (seconds for a large binary: the first `claudine-cli` tests took 5.2-5.9 s), with the time before `main` | the first exec after any Cargo command or archive extraction re-validates the re-created debug binary's ad-hoc signature; warm a large binary in a nextest setup script | [macos.md](macos.md#a-binarys-first-run-after-any-cargo-command-costs-06-s) |
| A test that enumerates fonts or audio devices takes seconds only on macOS, mostly kernel time, `CFBundleGetMainBundle` in a `sample` | CoreText and CoreAudio list the test executable's directory (`target/debug/deps`); give the test the `coretext-small-bundle` nextest setup script | [macos.md](macos.md) |
| A test or loop that flushes files is 10–100× slower on macOS than on Linux | std's `sync_all`/`sync_data` issue `F_FULLFSYNC` on Apple platforms (~25 ms each) | [macos.md](macos.md#file-flushes-cost-25-ms-each) |
| Green gates that did not test your worktree | Bash `cd <area>` followed `CDPATH` into the main checkout | [macos.md](macos.md) |
| WezTerm L2 tests time out at spawn or capture, or report `WezTerm not available`, a different set each run | too many concurrent `wezterm cli` clients for the GUI's main thread; the harness lets two run at a time | [macos.md](macos.md) |
| An L2 test that types `│` or another non-ASCII character is red only on macOS, the typed line garbled in the pane | bash 3.2 outside a UTF-8 locale; SSH from Linux forwards `LANG=C.utf8`, which macOS lacks. Type octal escapes (`\342\224\202`) through `printf` | this row |
| `no Python 3.10 or newer could be run` only on macOS, though a newer one is installed | something put `/usr/bin` (Apple's Python 3.9) ahead of Homebrew on `PATH`; keep the inherited order | this row |
| macOS host L2 red with a shell prompt in the captured frame | a host shell-startup prompt swallowed the input; not a repo defect | [macos.md](macos.md) |
| `just cross-check` green but `publishing no <environment> observation - …` | expected for an uncommitted tree (`the remote tested tree … is not this head's tree`), a head outside `origin/main`'s history, a forwarded filter, a native WSL2 leg, or, with legacy writes, a Linux/macOS leg (`… is not a rig environment for a version-1 record`) | [ci-evidence.md](ci-evidence.md#rig-legs-just-cross-check) |
| Slow on one leg only, or a timing delta under 15% | runner size and per-leg profile; noise is 5–15% per leg | [ci-runners.md](ci-runners.md) |

## Standing rules

- **CI cadence:** pull requests cover Linux/macOS (`ci:all-os` opts into
  all four); the post-merge queue (pushes to `main`, the main `recheck`
  dispatch) plans Linux, native Windows, and WSL2, never macOS; there is no
  nightly. A Windows or WSL2 failure surfaces in the push run on `main` and
  is fixed forward; before that, a pull request's run report lists
  the deferred Windows/WSL2 cells in its advisory evidence-coverage section,
  which never affects `ci-gate`. `just ci-seed` runs `main`'s open entries on
  the machine you are on (never through a rig; a Mac is owed none, and a native
  WSL2 run cannot count), so post-merge CI does not start them. To drive a rig,
  use `just cross-check`. Until the evidence authority is `r2`, a merge starts
  nothing and fails. Read `docs/topics/ci-cd.md`; WSL2 is never native
  Windows evidence.
- The Windows and WSL2 Level 2 CI cells are a **temporary policy gap**
  (`.github/ci/environments.json`, owner and expiry recorded there). Do not
  amend an acceptance criterion to exclude them; record the criterion as unmet
  with provisioning as the required change.
- A cross-compile is compile evidence, never behavioral evidence. Say which
  one you have.
- CI legs are compared within one environment only, on matched test
  identities, with three consecutive green runs as the evidence standard.
  WSL2 follows Linux code paths and is never evidence for native Windows
  ([ci-runners.md](ci-runners.md)).
- `ctx.*` path values, Markdown presentation, and a resolved `file` value's
  effective frontmatter text are portable (`/`); `absolute()` keeps the native
  spelling. Tests compare
  against the spelling the surface actually emits (`biscuit_file`'s
  `to_forward_slash_string` for portable surfaces).
- `#[cfg(unix)]` and `#[cfg(windows)]` test the **target**, not the build
  host. A `#![cfg(unix)]` inside a test file does not stop Cargo building that
  test's dev-dependencies for a Windows target; gate the dependency graph.
- Never override `CARGO_TARGET_DIR` on the `BUILD_WIN` host: each clone's
  `target` already sits on the large `CODING_DIR` volume, and an override can
  fill the system drive ([build-hosts.md](build-hosts.md)).

## Files

| File | Covers |
|---|---|
| [build-hosts.md](build-hosts.md) | The `BUILD_*` contract, standing clones, storage rules, `just cross-check` usage and gotchas, compiler cache, remote-process hygiene |
| [ci-evidence.md](ci-evidence.md) | Per-cell evidence reuse across environments and commits, which environment a proof counts for (native vs archive, WSL2), when a rig leg publishes, execution bans |
| [ci-runners.md](ci-runners.md) | Hosted runner sizes (macOS is the tightest), per-leg build and execution profiles, the anonymous API limit, cache quota, `main` cancellation, merge-gate bypass, cross-run noise and comparison rules |
| [linux.md](linux.md) | Ubuntu hook fixtures, shallow checkouts, `read_dir` order, `LANG=C`, wrap-dependent counts, `sysinfo` threads |
| [wsl.md](wsl.md) | The archive-mode contract, faithful reproduction on `BUILD_WSL`, provisioning failures (the 403 rate limit, a lost runner), the guest's packages, Level 2 on WSL, the guest's network-share `~/.config`, which red step means what |
| [windows.md](windows.md) | Environment and processes (handle inheritance, Job Objects, stack size, killing `git`, `python3` alias, batch arguments, Ctrl+C), POSIX tools shadowed on PATH inside recipes, current-directory locks, the `windows-latest` leg, compile evidence from macOS |
| [windows-paths.md](windows-paths.md) | Verbatim `\\?\` paths, home and cache known folders, 8.3 short names, separators, `file://` URIs, Markdown escapes, case-folded comparison vs read spellings, ported `repr` path quoting, junctions and reparse points, symlink targets (`/` and by-name `..`) |
| [windows-console.md](windows-console.md) | WezTerm on `build-win`, PowerShell output streams and encoding, a windowless ConPTY console for L2, attaching a console under nextest, which escape sequences survive the Windows OpenSSH server's conhost |
| [macos.md](macos.md) | `/var` symlink, Docker for Linux evidence, L2 capture wedges, terminal-detection forks, perf triage, lldb work counters, shell-init and `cd` traps, the kache `DYLD_*` link failure |

When you learn a new OS-specific fact the hard way, add it to the matching
file in the same change that fixes it, and add a row to the symptom table
when the symptom points somewhere non-obvious. Keep this file a router: facts
belong on topic pages.
