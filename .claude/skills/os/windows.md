# Windows

Part of the `os` skill; [SKILL.md](SKILL.md) is the index.

Native Windows is the environment most often broken by code that passed on
macOS and Linux. This page covers processes, the environment, shells,
current-directory locks, the `windows-latest` leg, compile evidence from macOS,
and handle queries. Path spelling is in [windows-paths.md](windows-paths.md);
consoles, WezTerm, and PowerShell are in [windows-console.md](windows-console.md).

## Environment and processes

- **Large Goose prompts can exceed the process command-line limit.** Native
  Windows CreateProcess counts UTF-16 units after quoting. The shipped
  implementation prompt crosses that limit on `goose run -t` and fails
  before Goose starts with OS error 206. Claudine keeps large headless
  prompts off argv with Goose's `--instructions -` stdin mode. Test with the
  full shipped prompt because a small provider probe stays below the limit.

- **Point Git's global config at `NUL`, not at Node's `os.devNull`.** Node's
  `os.devNull` is `\\.\nul` on Windows, and Git for Windows refuses it as
  `GIT_CONFIG_GLOBAL` (`fatal: unable to access '\\.\nul': Invalid
  argument`, exit 128), so every Git call fails. `NUL` works, as Rust tests
  here already pass it. `.github/actions/draft-release-notes/notes.ts` picks
  `NUL` on `win32` and `/dev/null` elsewhere. Python's `os.devnull` is `nul`
  and works.

- **Environment variable names are case-insensitive.** Matching an exact
  spelling while iterating `env::vars()` misses `Path`/`PATH`; compare
  ASCII-case-insensitively. `env::var_os("PATH")` is fine.
- **Handle inheritance blocks `.output()`.** Rust std spawns with inheritable
  handles, so a detached grandchild started with `Stdio::null()` still holds
  the parent's pipe write ends, and `.output()` waits for it. Symptom: a
  Windows-only failure whose elapsed time equals some child's timeout while
  the exit status is success. Use `sniff::process::configure_detached_child`,
  which clears `HANDLE_FLAG_INHERIT` on the current stdio before setting the
  detached creation flags. Unix fds are close-on-exec and never show this.
- **Read OS facts in-process, not through a command, on a hot path.** A spawn
  costs 30–50 ms here. Sniff's timezone name came from `tzutil /g`, and
  Darkmatter captures the datetime context for every loop and lifecycle
  expression, so a 100-container sequence test took 12 s instead of 0.6 s.
  `GetDynamicTimeZoneInformation().TimeZoneKeyName` is the same ID, except
  that `tzutil` appends `_dstoff` when automatic DST is off
  (`sniff/lib/src/os/time.rs`). Removing such a delay can expose a race it
  was hiding: parallel group legs then collided on `tempfile::persist` (see
  the open-readers item below).
- **`std::env::temp_dir()` ignores `TMPDIR`.** It reads `TMP`, then `TEMP`,
  then `USERPROFILE`. A fixture that redirects only `TMPDIR` writes into the
  host's real temp directory, and a later run trips over the leftovers. Set
  all three, as biscuit-speaks' `TtsFixture` does.
- **`%TEMP%` may be writable by other accounts.** Tools that run commands as
  a restricted sandbox user give that user modify rights on it, and everything
  created inside inherits them. A test of code that refuses shared
  directories needs a directory under `%LOCALAPPDATA%`
  (`observed-mqtt/lib/tests/common/private_temp.rs`).
- **Overriding `USERPROFILE` alone breaks the per-user known folders.**
  `dirs::data_local_dir()`/`data_dir()` resolve `AppData\Local`/`Roaming`
  beneath `USERPROFILE` through `SHGetKnownFolderPath` and require them to
  exist (`LOCALAPPDATA`/`APPDATA` are not consulted), so a bare temp home
  yields `None`. Create both directories under the fixture home.
  `dirs::home_dir()` accepts a bare directory.
- **Python's piped stdout is cp1252 on a Windows runner.** Printing any
  non-ASCII character raises `UnicodeEncodeError` once output is piped, which
  turns a cell red after every test passed. `_package-ci.yml` and
  `_wsl-ci.yml` set `PYTHONUTF8=1` at workflow level, and a contract test keeps
  it there. Read the job's last step before blaming the runner.
- **`python3` may spawn successfully and still not be Python.** Windows ships
  App Execution Alias stubs that exit non-zero with "Python was not found", so
  `Command::new("python3").output()` returning `Ok` proves nothing, and a skip
  guard written against `Err` fails instead of skipping. Probe `--version`,
  require `status.success()`, and also try `python` (the hosted runner's real
  name); see `fn python_interpreter` in `scripts/ci-rollup-tests.rs`.
- **A skipped Python-gated test still prints PASS.** When an SSH session on
  `BUILD_WIN` resolves `python3`/`python` to a stub, tests gated on
  `python_interpreter()` skip and nextest reports a near-instant PASS. Before
  a `just cross-check` that needs Python, prepend a verified interpreter
  directory to a process-scoped `PATH`, and read the captured output for the
  test's own lines rather than trusting PASS. Host-specific spellings are in
  [build-hosts.md](build-hosts.md).
- **Run Windows tests from PowerShell, not Git Bash.** An agent's Bash tool
  on Windows is Git Bash (MSYS). Any process descended from it, including a
  `powershell.exe` it launches, can see a local-transport `git push` crash
  with `0xC0000005` (`STATUS_ACCESS_VIOLATION`) and empty stderr; the same
  tests pass from PowerShell. The trigger is the MSYS ancestor, not an
  environment value, so reproduce a Windows failure from the PowerShell tool
  before diagnosing it.
- **A Cygwin entry on the machine `PATH` takes over `just` recipes.** Machine
  entries precede user entries, so `bash`, `env`, `mktemp`, and `python3`
  resolve to Cygwin. A `#!/usr/bin/env bash` recipe then makes `/tmp/…` or
  `/cygdrive/…` temp paths that native Python cannot open (`FileNotFoundError`
  from `just test-evidence` or the pre-push hook), and with Cygwin merely
  present its `git` children can segfault (exit 139). Use a process-scoped
  `PATH` that drops every `cygwin` entry and prepends
  `C:\Program Files\Git\usr\bin` and the real Python directory.
  - From Git Bash, the Cygwin `python3` shim (`/c/cygwin64/bin/python3`)
    fails outright: it `exec`s `/cygdrive/c/.../python.exe`, a path only
    Cygwin resolves. The pre-push hook's `ci-push` runs each candidate's
    version probe, so a failing shim is skipped for `py -3` or `python`; a
    `just ci-local` started by hand has no such probe and fails with
    `FileNotFoundError`. Put the real Python directory (it has `python3.exe`)
    first on `PATH`, or hand an interpreter over with `BISCUIT_CI_PYTHON`.
  - Git for Windows cannot open a `/cygdrive/c/…` path either. On
    `build-win`, a recipe shell's `TMPDIR` can be such a path, so a Nextest
    setup script that makes a fixture under it fails at `git -C … init`.
    Convert every path a recipe hands to native tools with `cygpath -m`
    (`C:/…`), as `_ci_build_archive_fixture` in `just/devops.just` does.
  - A Cygwin program run by a Git Bash (MSYS) recipe mixes two POSIX
    runtimes. On `build-win-native` the `ci-push` parity tests ran the real
    `ci-local` recipe under Git's `usr\bin\bash.exe` with `jq` found first
    in `C:\cygwin64\bin`; alone every test passed, but with about 80 tests in
    parallel `jq --binary -r …` died with exit 139 and empty output (found
    with `SHELLOPTS=xtrace` in the child's environment, which turns on Bash's
    trace without editing the recipe). A fixture that looks tools up on
    `PATH` skips any directory holding `cygwin1.dll`
    (`scripts/ci-push/integration/evidence_fixture.rs`).
  - Each `x="$(jq …)"` in a Git Bash recipe is an MSYS fork plus a program
    start, about 50 ms on `build-win-native`. Read several facts from one
    document in one `jq` and split its lines in Bash: folding the `ci-local`
    gate loop's six per-package reads and three scope reads (and a
    `sed | wc | tr` count) into two calls made a real-recipe push about
    0.6 s faster there (A/B, 6.45–6.78 s → 5.83–6.20 s).
- **`mktemp` and `cygpath` can come from different installs.** Over SSH, one
  script got Cygwin's `/tmp` from one and Git's from the other, so the converted
  scratch path did not exist. A script that hands paths to native programs makes
  its scratch directory with Python (`tempfile.mkdtemp`, then `.as_posix()`) and
  converts only checkout paths with `cygpath -m` (`scripts/ci/open-entries.sh`).
  Bash also looks up `C:\dir\tool.exe` on `PATH`, because it has no `/`, and a
  Bash stub written by Python in text mode ends its last argument with `\r`.
- **Git for Windows' system config sets `core.autocrlf=true`.** A test
  fixture that passes `-c core.autocrlf=false` only on its own `git` calls
  still gets CRLF files from production code that runs Git in the fixture
  repository (a `git worktree add` checkout read back as `"first\r\n"`).
  Write `core.autocrlf = false` into the fixture's `.git/config`; the real
  repository is covered by `.gitattributes` (`eol=lf`).
- **Bash scripts lose data on Windows three ways:**
  - Native `jq.exe -r` ends lines with CRLF, so a value read back keeps a
    `\r` and matches nothing (for example a PR base of `main\r`). Use
    `jq --binary`; `just ci-local` does when `OS=Windows_NT` (the pre-push
    hook's `ci-push` reads JSON in Rust and runs no `jq`). Cygwin's `jq` writes LF and hides this,
    on `BUILD_WIN` too: put the released `jq-windows-amd64.exe` first on `PATH` to
    reproduce a hosted failure.
  - `subprocess.run([bash, "-c", script])` lets MSYS/Cygwin bash re-split the
    script at nested quotes and run only the first fragment, exiting 0. Write
    the script to a file and run `bash <file>`.
  - Interpolating `{{ args }}` into a bash recipe eats a path's backslashes.
    Pass paths with forward slashes (`Path.as_posix()`).
- **Bash runs a command word as a path only when it contains `/`**; any
  other word is looked up on `PATH`. So `"$CI_BUILD_BIN" produce` with
  `CI_BUILD_BIN=C:\…\ci-build.exe` fails under Git Bash with `line 34:
  C:\…\ci-build.exe: command not found`, though the file exists. Hand a
  script an executable as `C:/…/ci-build.exe` (`replace('\\', "/")`); a
  native path is fine as an argument, which Bash only opens.
- **`cmd /C` cannot start a command with `@1>&2`**; it runs a command named
  `1`. Write `@(1>&2 echo x)`, which also avoids the trailing space that
  `echo x 1>&2` leaves.
- **A `.cmd`/`.bat` cannot receive an argument containing a newline** ("batch
  file arguments are invalid"). A fake provider that gets a multi-line prompt
  must be a compiled `.exe` (see claudine's `inline_compose_hash` fixture).
  Real npm shims hit this too, so `claudine::child_environment::command`
  starts an npm `cmd-shim`'s target directly (`claudine/lib/src/npm_shim.rs`);
  a batch file of any other shape still fails.
- **Two `cmd` processes appending to one file at once collide.** `echo x>>f`
  from parallel group legs fails one leg with "The process cannot access the
  file because it is being used by another process"; POSIX `>>` never does.
  Give each concurrent writer its own file and merge them in the assertion
  (claudine's `document_environment_routes::group_leg_shells_row`).
- **`cmd.exe` keeps `''` as two characters.** Exact-approved lifecycle and
  sequence shell bytes run under the host shell (`cmd /D /C` here), by the
  documented rule that bytes keep the system shell's grammar (fixtures rely
  on `echo` and on `&` chains). The exact key is spelled with POSIX quoting,
  so `''` reads as `""` in the key but reaches the program as `''`. A
  portable test or prompt writes the empty word as `""`. Moving Windows to
  starting the split arguments directly was tried and reverted on
  2026-11-01: it broke about 20 fixtures and a shipped example that use
  `cmd.exe` built-ins.
- **A Claudine lifecycle `stdout` prints `\\` as `\`.** A `{{ seq.outputs }}`
  holding a Windows path therefore reaches stdout as `["C:\Users\…"]`, which
  is not JSON. Redact path strings in the text before parsing
  (`sequence_frozen_graph::redact_rewrites`); macOS paths hide this.
- **An ambient `Terminal::default()` renders differently on the Windows
  runner.** It detects no color there, and at `ColorDepth::None` inline code
  keeps its literal backticks, so a prose assertion that passes on macOS
  fails. Pin the terminal (`Terminal::new_optimistic(80)` or a builder with an
  explicit `color_depth`) in rendering tests.
- **Spawn cost dominates many small processes.** Each git process costs tens
  of milliseconds on Windows versus a few on macOS, and git for Windows routes
  a local-path transport through MSYS `sh.exe`. Symptom: a Windows-only
  timeout where `GIT_TRACE=<file>` shows the same metadata command repeated.
  Do not raise the budget: read metadata in-process (`worktree`'s
  `git_metadata`, `sniff`'s `gix` use) and keep git for transport. A `.cmd`
  shim adds a `cmd.exe` launch to every call, so a fake git in a fixture should
  be an `.exe` (`claudine-fake-relay` with `"forward": true`), and a fixture
  repository's config is cheaper written straight into `.git/config`.
- **`git` on `PATH` is a launcher that starts a second process.**
  `<top>\cmd\git.exe` (`compat/win32/git-wrapper.c`) sets `MSYSTEM`,
  `PLINK_PROTOCOL`, `HOME` (when unset), and a `PATH` prefix of
  `<top>\mingw64\bin;<top>\usr\bin;%HOME%\bin;`, then starts
  `<top>\mingw64\bin\git.exe` and waits: 100 × `git --version` took 2.7 s
  through it versus 1.6 s direct. Calling the real binary bare is not
  equivalent (it puts `%HOME%\bin` first); setting the four variables the
  launcher's way is. `worktree::git::command()` does that, resolved once per
  process, and falls back to plain `git` for other layouts or a
  `<top>\etc\git-bash.config`. `where.exe git` lists both; the first is the
  launcher.
- **Git for Windows 2.56 moved x86_64 from `mingw64` to `ucrt64`** (the
  hosted `windows-latest` image has it; `MSYSTEM=UCRT64`). Code that
  hardcodes `mingw64` misses it. Some hosts also put `<top>\<prefix>\bin`
  (the real binary) first on `PATH` instead of `<top>\cmd`; reproduce a
  failure of that shape on a rig by prepending `<top>\mingw64\bin` to a
  process-scoped `PATH`. `worktree::git::command()` treats that as a direct
  entry and runs it with the inherited environment. gix-path before 0.14
  (gix before 0.89) read `EXEPATH` only for `clangarm64`/`mingw64`/`mingw32`,
  so on `ucrt64` it ran `git --exec-path` and reported `<top>` as the system
  prefix; the workspace's gix 0.90 (gix-path 0.14) reads all four. A gix
  upgrade is an API migration across every gix consumer, not a version bump:
  0.90 replaced the typed error enums with `gix::Error` (match a "not found"
  outcome with `downcast_any_ref::<gix::discover::upwards::Error>()` or
  `try_find_reference`, not on variants).
- **A rig receipt does not prove the hosted Git layout.** `build-win` runs
  Git 2.55 (`mingw64`); the hosted image runs 2.56 (`ucrt64`). A passing
  `cross-check --os windows` observation is keyed on package, environment,
  and inputs, not on the Git layout, so post-merge CI reuses it for
  `windows-latest` and skips a hosted run that would fail on `ucrt64`. Test
  layout-dependent Git behavior against a disposable `ucrt64` install (next
  item) before you rely on a rig receipt for it.
- **The hosted installation can hold a second build's directory too**, and
  `sniff::programs::git_program` recognizes no installation with two. A test
  that needs a recognized one builds it: a copy of `cmd\git.exe` (the launcher
  resolves a junction and would find the real installation) beside junctions to
  `usr` and one build (`test_installation::OneBuild`). To reproduce the
  two-build layout, junction both `mingw64` and `ucrt64` to the rig's `mingw64`
  and put that installation's `cmd` first on `PATH`.
- **Reproduce the hosted `ucrt64` layout without touching the rig's shared
  install:** download `PortableGit-<version>-64-bit.7z.exe` from the
  git-for-windows releases and run it with `-o<dir> -y`. It unpacks, then
  hangs in its post-install `git-bash.exe` with no desktop; stop that
  process. `<dir>\cmd` and `<dir>\ucrt64\bin` then work as the launcher and
  direct entries.
- **The first `gix` open in a process starts three processes** unless
  `EXEPATH` names an installation with exactly one prefix directory: gix-path
  runs `git config -lz --show-origin` (and `git --exec-path` for its system
  prefix) through the launcher to find the system config (launcher, real
  `git.exe`, `conhost.exe`; cached per process). Its `--exec-path` fallback
  now derives the same prefix as the hint, so a test that the hint is used
  must assert that no such process started, not compare prefixes. Git Bash sets `EXEPATH`; SSH, PowerShell, and CI shells do not, so
  `wt` and `sniff` set it to the installation's `<top>` in `main`
  (`sniff::programs::git_program::name_installation_for_gix`, before any
  thread starts). In a short-lived
  process that opens no other repository, "read it in-process" turns one
  `rev-parse` into three. Diagnose with `GIT_TRACE2_EVENT=<dir>` (one file per
  git process, with `cmd_ancestry`; a parent that wrote no trace is the
  launcher).
- **`Start-Process -Wait` hangs after a Cargo build finishes.** PowerShell 7
  waits for every process in the started process's job, and the MSVC linker
  leaves `vctip.exe` (its telemetry helper) running there for many minutes
  after `cargo` exits. A rig script that runs `cargo nextest` through
  `Start-Process -Wait` reports nothing until then. Use `-PassThru` without
  `-Wait` and call `$p.WaitForExit()`, which waits for that process alone.
- **A started PowerShell writes into the user profile even with
  `-NoProfile -NonInteractive`.** `pwsh` 7 creates
  `AppData\Local\Microsoft\PowerShell\StartupProfileData-NonInteractive`
  (its startup JIT profile); Windows PowerShell 5.1 writes the same file
  under `AppData\Local\Microsoft\Windows\PowerShell` when that folder
  exists (in every real profile it does) and creates an empty
  `AppData\Roaming` if it is missing. Both resolve these through the known
  folders, which follow **`USERPROFILE`**: setting `LOCALAPPDATA` alone
  moves nothing, and `DOTNET_MultiCoreJit=0`/`COMPlus_MultiCoreJit=0` do not
  stop the write (measured on `build-win`, 7.6 and 5.1, 2026-11-24). Sniff's
  `windows_shells::probe` therefore points `USERPROFILE`, `LOCALAPPDATA`,
  and `APPDATA` at a private temp folder it deletes afterwards. Any other
  read-only code that starts PowerShell needs the same. Proof:
  `windows_shells::tests::a_real_powershell_probe_answers_and_leaves_the_profile_unchanged`.
  Each real shell probe costs about 0.2–0.5 s, so `claudine doctor` CLI
  tests set the `test-fixtures` seam `CLAUDINE_TEST_DOCTOR_SKIP_SHELL_PROBES`
  except in the one healthy-home case, which compares the whole fixture
  home.
- **Directory timestamps read by enumeration lag on NTFS.** A parent's
  `LastWriteTime` seen through `Get-ChildItem`/`read_dir` metadata can
  change shortly after a child was created even though nothing new was
  written. A before/after snapshot compares entries and file bytes, not
  directory times.
- **Defender is about a quarter of a parallel test run's CPU on
  `build-win-native`** (`MsMpEng` 120–145 of ~575 CPU-s; Search, `System`,
  and `svchost` another 80–90). Roughly 5 ms per process start, 2–5 ms per
  fresh `%TEMP%` file, 31–36 ms per `git init`. Mostly asynchronous, so it
  hides in a lone test and shows as 2–3× inflation in a full parallel run.
  The hosted `windows-latest` image disables real-time monitoring, so this
  host is slower than CI per process. Never change the host's Defender
  settings; cut processes and fresh files.
- **A command line containing `append:` costs about 0.2 s, one process at a
  time,** on `build-win` with Defender real-time protection on. The match is
  case-insensitive anywhere in the line (`append::x`, `zz::append:1`,
  `Append::x`; not `appends::`, `append_protocol::`, `append1`), the result
  is cached per exact command line for well under a minute, and the holds
  serialize across processes: eight concurrent `l1.exe --exact append::xN`
  took 1.37 s against 0.12 s for `anchors::xN`. Nextest puts the test's full
  name on each test process's command line, so a test module named `append`
  queued its 33 tests to 5.5–6 s in a package run, and delayed the unrelated
  tests started behind them. Never name a test module (or any path segment
  before `::`) `append`; evidence-client's is `append_protocol`. Probe a
  suspect word with `l1.exe --exact <word>::<random>` timed from PowerShell:
  a filter that matches no test still pays.
- **A test process pays about 0.8 ms for its first open of each existing
  file** on `build-win` (B: checkout), and pays it again in every new
  process even when nothing changed: opening the ~9,800 scoped files of the
  repository took 7.9 s, and reading all 172 MB again in the same process
  0.6 s. `git grep --threads 1` over the same tracked files took about 2 s
  and 16 threads in the test barely helped (7.3 s). A whole-repository scan
  should let Git rule out clean tracked files and open only the rest
  (`darkmatter/lib/tests/l1/current_root_migration_guard.rs`: 7.3 s → 1.1 s).
  The helper is `darkmatter/lib/tests/git_prefilter/mod.rs`. Splitting such
  a scan across nextest processes does not fix it on its own: 3,848 Markdown
  files per test cut into seven tests took 3.5–4.5 s each, against
  5.2–5.5 s unsplit, in the same filtered run. With Git's prefilter the
  seven took 0.3–1.4 s (`shipped_schema_corpus`). Git's working-tree grep
  never reads through a link (a tracked one, or a link replacing a tracked
  file), so its silence is applied only to regular files, judged by the
  walk's `DirEntry::file_type` (`CleanTracked::skips`); a `symlink_metadata`
  per file would cost about what the skipped open did.
  The archive-path guard measured the same: 3.9 s of its 4.75 s alone was
  `read_to_string` over 6,040 `.rs` files (112 MB) in the test process, while
  a standalone Rust program started from PowerShell read them in 0.36 s
  (`files_git_clears` in `tools/test-toolkit/src/archive_guard.rs`).
  Clear only what Git actually grepped: an `ls-files -v -s` entry tagged `H`
  with mode `100644`/`100755`, whose working-tree entry is not a symlink.
  `git grep` skips `120000` entries and does not read through a working-tree
  symlink the index still lists as regular, so a negative result says nothing
  about either; tracked `.rs` symlinks were once counted as checked unread.
  `cross-check --os windows` tests a fresh `git worktree add`, so every run
  is a first open.
- **Reopening a file this process just wrote costs about 3 ms per file, once,**
  on `build-win` with real-time protection on; later opens in the same
  process cost about 0.3 ms. Writing ~190 small files took 0.12 s and the
  first read of them back 0.57 s, alone. A new file renamed over an old one
  costs about the same each time: 140 acknowledgment writes (a temporary
  file, then a rename) took 0.37 s alone and 0.63 s with six such tests at
  once. Reading back what was staged on disk is the protocol's own cost,
  so count new files rather than reads when a disk-heavy test is slow only
  here; evidence-client's differential tests open their staging with
  `PendingStore::open_unrecoverable` (`test-fixtures`), which records no
  acknowledgment files, and went from 4.2–4.5 s to 3.0–3.2 s in the package
  run (2026-11-26).
- **The `build-win` checkout holds Git symlinks as plain files**
  (`core.symlinks` off). `.claude/skills/system-one` and
  `.claude/skills/claudine/topics` are 39-byte text files there rather than
  links into `claudine/docs`, so a walk through `.claude/skills` finds fewer
  files on Windows than on Linux or macOS. A per-directory count floor must
  not depend on files reached through a link.
- **A freshly copied executable costs about 0.3 s on its first run** on
  `build-win-native` (Defender scans it; later runs take about 10 ms). A hard
  link to a file that has already run costs about 20 ms. A test fixture that
  installs one stub `.exe` under several names should hard-link them to one
  file rather than copy each (`scripts/ci-push/integration/fixture.rs`
  `link_or_copy`: 0.35–0.75 s per `ci-push` parity test). A nextest archive
  run extracts its binaries under `%TEMP%`, the fixtures' own volume, so the
  link can be to the extracted binary itself. The first launch of a freshly
  extracted large binary (28 MB `ci-push.exe`) took about 0.55 s once per run.
  Claudine CLI tests install the fake provider with
  `CliProcessFixture::install_fake_provider`, which links this way.
  The archive tests' toolchain-free PATH (`toolchain_free_path` in
  `scripts/ci-build-archive-tests.rs`) copied the 21 MB `cargo-nextest.exe`
  and `just.exe` per test; hard-linked, the canonical L1 recipe test went
  4.75 → 3.7 s alone and the relocation tests 1.9 → 1.3 s on `build-win`.
  Writing the copy is cheap (8–20 ms for a 19 MB exe); the scan is on launch.
  For a large binary a new hard-link name is not enough: a fresh link to the
  35 MB debug `ci-build.exe`, already run from another link, took about
  0.45 s at its first launch every time, and later launches from the same
  path did not. The `build-ci-build` setup script (`_ci_build_for_tests`)
  therefore launches the shipped path once, and the feature-attribution
  tests run that path itself rather than a private link (the wrapped-build
  test went 5.06 → about 4.0 s alone with the changes around it).
- **Each `just <recipe>` call costs about 0.25 s on `build-win`, against
  0.04 s for `just --summary` or `bash -c true`.** The run evaluates the
  load-time backticks (`_recipe_bash_bin` in `just/shell.just`), each a
  recipe shell, before the recipe's own script starts. Read a file with
  `read()` rather than a `cat` backtick: the root justfile's
  `KACHE_MIN_VERSION` and `just/spec.just`'s unused `date +%F` were two more
  backticks per start, and removing them took the canonical L1 recipe test
  (`ci-build-archive`) from 3.75 to 1.7 s alone. A nested `just` inherits `_recipe_bash_bin`
  through the exported `BISCUIT_RECIPE_BASH_BIN` and skips its backtick, which
  brought a nested start to about 0.15 s. A tier recipe nests about ten such
  calls (`_storage_preflight` alone is 0.6 s), so one `just _test` in archive
  mode costs about 3.5 s before nextest itself, and a test that loops over the
  three tier recipes pays it three times: stamp one test per recipe. Each
  nested shebang recipe is about 0.11 s even when its body only prints
  (`cygpath`, `env`, then the recipe's bash); prefer a recipe dependency, which
  runs in the same `just`, over a `just <recipe>` line where order allows, and
  check a callee's no-op conditions before starting it. `_test_threads`
  (`sniff cpu` plus `jq`) costs about 0.45 s per package unless
  `NEXTEST_TEST_THREADS` is set. test-toolkit's JUnit staging fixture
  (`just test` over a two-crate workspace importing `just/devops.just`, real
  nextest) went from 6.3 s to 4.0 s alone with those changes, then to 3.2 s
  alone and 4.3–4.6 s in the package run after the next two items and
  keeping the inherited `BISCUIT_RECIPE_BASH_BIN` when it scrubs `BISCUIT_*`; its
  other contracts use a scripted nextest (`BISCUIT_NEXTEST_BIN`) or call the
  staging recipes directly.
- **Every external command and every `$(...)` in a recipe is a process
  start, and a shebang recipe is three.** A Windows process-start trace of
  that fixture (`Win32_ProcessStartTrace`, one run) counted 163 starts: 42
  `bash.exe` (each `$(...)` and each external command forks the shell first),
  13 `cygpath.exe` and 14 `env.exe` (just translating each
  `#!/usr/bin/env bash`), 12 `just.exe`, 11 `kache.exe`. Printing a line
  through a nested `just _report_elapsed` cost about 0.1 s per package;
  `$(date +%s)` and plural-suffix subshells in `_test_run_scope` about 0.1 s
  per run. Prefer bash builtins (`${EPOCHSECONDS:-$(date +%s)}` keeps bash
  3.2 working) and print in the calling recipe.
- **Cygwin's bash drops an empty variable from a native child's
  environment; MSYS (Git Bash) keeps it.** A test that sets
  `RUSTC_WRAPPER=""` to turn off the host's `build.rustc-wrapper = "kache"`
  reaches Cargo with the variable unset when a Cygwin bash recipe sits
  between them, so Cargo falls back to the host config and runs `kache` for
  every `rustc`. Bash itself still sees the empty value (`${RUSTC_WRAPPER-unset}`
  prints nothing); `env` in the same shell does not list it. Write the
  override into the fixture workspace's `.cargo/config.toml`
  (`rustc-wrapper = ""`), which outranks the host config. An empty
  `rustc-wrapper` also turns off Cargo's rustc information cache
  (`failed to calculate rustc fingerprint`), so every Cargo command there
  probes the compiler again; it suits a fixture that is built, not one
  resolved by many `cargo tree` calls.
- **Some tests' processes start slowly on `build-win`, and Nextest starts
  them one after another.** For 17 of the 20 tests of Darkmatter's
  `base_schema_end_to_end`, 0.18-0.47 s (sometimes 2.0 s) passed between
  the process's creation and the first line of the test, with under 16 ms of
  CPU; the same three tests always started in about 16 ms, in three runs, and
  the tests of the modules before and after started at once. Each next
  process was created only when the previous one reached its test, so with
  ten slots a test's reported time included up to nine other launches:
  5-8.5 s in a package run for tests whose bodies take 0-0.7 s. What delays
  those launches is not identified (same executable; only the test name on
  the command line differs). A Windows-only Nextest test group of three
  bounds it (`darkmatter-windows-base-schema` in `.config/nextest.toml`);
  the `rust-testing` skill's `test-speed.md` has the probe.
- **A default-profile Nextest override reaches the rig's `ci` profile.**
  `platform = { host = "cfg(windows)" }` on a `[[profile.default.overrides]]`
  entry took effect in `just cross-check --os windows`; `--test-threads N` and
  `--success-output final` pass through as extra arguments (the expected-test
  listing step prints an `unexpected argument` error for them and the run
  proceeds).
- **A direct process launch needs a standalone executable.** `echo` is a
  `cmd.exe` built-in on native Windows. A fixture for an approved `::shell echo`
  expansion still needs `CliProcessFixture::install_echo()` so the command can
  run after preflight.
- **Canonicalization can contact a UNC server.** A lexical path display or
  finding key can use the supplied share path without opening it. A synthetic
  `\\server\share` diagnostic took 13.886 seconds on `build-win` after a
  canonicalization call was added to finding construction.
- **A `has_alias`-family probe in a CLI test starts the inherited login
  shell.** `CliProcessFixture` inherits `SHELL`, and Darkmatter's
  `has_alias`/`has_builtin_function`/`has_user_function`/`can_execute`
  start that shell with its profile on every real evaluation. On `build-win`
  two `claudine-cli` tests whose real run evaluates `has_alias('zz')` took
  10–13 s, and 3 s once the child's `SHELL` was removed
  (`dry_run_discovery_shapes.rs::command_for`); with no `SHELL`, the Windows
  fallback looks for `pwsh`/`powershell` on the fixture's `PATH`, which holds
  neither. Remove `SHELL` unless the probe's answer is the subject.
- **A Python helper process costs far more than its interpreter start.**
  Measured on `build-win` (Python 3.13): `python -c pass` about 21 ms, about
  45 ms when a Git Bash recipe starts it. With `PYTHONDONTWRITEBYTECODE=1` and
  no `__pycache__` beside the source (a fresh fixture or temporary worktree),
  every start recompiles what it imports: `scripts/ci/schema.py` alone is
  31 ms, and the 6,000-line planner about 0.15 s. A script run as a file
  (`python x.py`, `runpy.run_path`) is never cached; `runpy.run_module` reads
  and writes bytecode beside the module. `platform.system()` and
  `platform.release()` run a WMI query (about 50–100 ms) on their first call in
  each process. So a pipeline of helper processes costs about 0.15–0.25 s per
  helper there before any `git` child; count helper processes, not lines of
  Python. Profile with a `sitecustomize.py` on `PYTHONPATH` that wraps
  `subprocess.run` and `atexit`-logs `sys.argv` (and, optionally, `cProfile`),
  and Bash with `SHELLOPTS=xtrace PS4='+${EPOCHREALTIME} '` in the child's
  environment; both reach every descendant without editing the code.
- **`PYTHONDONTWRITEBYTECODE=1` stops writing bytecode, not reading it.**
  Importing two large helper modules took about 130 ms
  uncached and 76 ms with a valid `__pycache__` beside them. A fixture that
  compiles its committed helpers once (`compileall`, in the interpreter start
  it already makes; `__pycache__/` is ignored there) saves every later
  helper start that recompile, even though `ci-push` sets the variable.
- **Budget an L1 test by what one push costs under the full suite.** In the
  `repo-deps` owning-suite run on `build-win` (12 logical CPUs, 900+ tests
  beside Cargo-building `ci-build` tests), a `ci-push` parity push with a stub
  gate cost about 3.0 s when it published nothing and 3.8 s when it published
  a receipt; the real `ci-local` recipe run directly about 2.6–3.3 s; and
  seeding prior evidence through the real helpers in one interpreter about
  0.8 s. A push through `ci-push` and the real recipe together therefore
  cannot fit 5 s there; ask each question at its own boundary (recipe run
  directly, hook with a modeled gate, verifier over seeded evidence) and pin
  the boundaries to each other.
- **Ten process-heavy tests at once saturate `build-win`.** In the
  `repo-deps` package run, ten `ci-push`/`ci-build` tests that each start
  dozens of processes held its 12 logical CPUs at 100% (run queue 10-35) and
  pushed 2.7-4.2 s tests to 5-7 s. Capping them at four, started after the
  cheap tests, brought the slowest to 4.4 s (`repo-deps-processes-windows`
  in `.config/nextest.toml`; `rust-testing`'s test-speed.md section 11).
  Sample load during the run (`Get-Counter '\System\Processor Queue
  Length'`) before blaming contention: idle CPU with stalled tests is a
  wait, such as an un-faked network call.
- **Batch `git` reads in a Python helper.** One
  `git cat-file --batch-check=%(objectname)` answers every
  `rev-parse --verify` a helper makes and whether a ref exists, and `git ls-tree` takes several
  pathspecs and lists their union. In the `ci-push` parity fixtures that took
  a push from 24 helper `git` children to 13. A fixture's `PATH` that names
  Git's `<prefix>\bin` (and the `usr\bin` the launcher would add, for the
  local transport's `sh`) instead of `<top>\cmd` made each of those about
  20 ms instead of 30 ms (`scripts/ci-push/integration/evidence_fixture.rs`
  `fixture_git`).
- **Fresh files are slow to write and slower to read back.** A ~400-file
  libgit2 fixture took 1.9 s as loose objects, and `Index::add_all` over the
  fresh tree 1.2 s (7 ms on macOS). For a `git2` fixture, add a mempack
  backend (`odb.add_new_mempack_backend(1000)`), `dump` it once into
  `odb.packwriter()`, reopen, stage only the paths each step changed, and
  write the index and branch once (sniff's `build_large_monorepo`: 6.5 s →
  2.1 s, identical commit IDs). A `git fast-import` of fewer than 100 objects
  still writes them loose unless run with `-c fastimport.unpackLimit=0`, and
  `git init` copies the sample hooks unless given `--template=`; both matter
  when the repository is copied per caller (the release-path driver's
  template went from 36 loose objects to one pack).
- **A refused loopback connection takes about 2 s.** Windows retries the SYN
  to a closed `127.0.0.1` port before reporting refusal, so a test that
  expects a refused request to fail inside a deadline passes alone and fails
  under load. Assert only what holds either way, or accept and close instead
  (`ProxyStub::closing_after` rather than `ProxyStub::refusing`).
- **An SSH session's processes are already in a Job Object that forbids
  nesting**, so `AssignProcessToJobObject` fails with `ERROR_ACCESS_DENIED`
  (spelled `0x80070005` by the `windows` crate, not `os error 5`). Treat it as
  non-fatal and degrade to terminating the child alone, as `windows_wait_loop`
  does. Code that spawns through a Job behaves differently under
  `just cross-check` than in an interactive session; check `IsProcessInJob`
  before blaming the code. That degrade-to-direct-child fallback is
  `windows_wait_loop`'s provider policy only: Sniff's shared
  `ProcessTree::attach` reports the assignment failure and every caller fails
  closed, so on such a host an owned spawn fails rather than running unowned
  ([process trees](../../../sniff/docs/topics/process-trees.md)).
- **The lifecycle `edit` launcher on Windows** (`darkmatter/lib/src/editor/launch.rs`,
  using `sniff::process::ProcessTree`) differs from Unix in three ways:
  - *Job assignment before the editor runs.* The editor is spawned
    suspended, assigned to a kill-on-close Job, and only then resumed, so
    nothing it starts escapes the Job. If assignment fails
    (`ProcessTree::attach` returns an error) the editor is killed and the
    edit fails; it does not degrade the way `windows_wait_loop` does. A
    successful edit clears kill-on-close before closing the Job
    (`ProcessTree::release`), so a GUI window the waiting client started
    stays open; if clearing fails, the Job is closed (the editor with it)
    and the edit still succeeds with a warning. Cancellation terminates the
    Job (no grace period). See
    [process trees](../../../sniff/docs/topics/process-trees.md).
  - *Shared console.* There is no foreground handoff
    (`sniff::process::ForegroundHandoff` is always inactive off Unix): a terminal editor shares the host's console
    and is not given its own process group. A Ctrl-C the console turns into
    `CTRL_C_EVENT` reaches the host too, so `md compose`'s `ctrlc` handler
    (or Claudine's console handler) records an interrupt and the launcher's
    20 ms poll terminates the Job, cancelling the run. On Unix the same
    press reaches only the editor. An editor that turns off processed input
    reads Ctrl-C as a key and nobody is interrupted. Claudine's lifecycle
    shells get the same inactive guard; they start with
    `CREATE_NEW_PROCESS_GROUP`, whose group ignores `CTRL_C_EVENT` by
    default, so a typed Ctrl-C is handled by Claudine's console handler
    rather than by the command.
  - *`.cmd` shims.* The resolver looks the configured token up with Sniff's
    `find_program` (the `which` crate, honoring `PATHEXT`), so `EDITOR=code`
    becomes the full `...\bin\code.cmd` path and `Editor::identify` strips
    `.cmd` to add `--wait`. `Command::new` on that path runs it through
    `cmd.exe` with std's batch quoting; a bare `Command::new("code")` would
    look only for `code.exe`. The batch-argument limit above applies to the
    target path. No test launches a real `.cmd` editor; the fake editor is
    installed as `code.exe`.
- **`io::Error::from(windows::core::Error)` keeps the HRESULT as the raw OS
  error**, so a missing file reports `0x80070002` with an uncategorized kind,
  never `NotFound`. Before branching on `ErrorKind`, unwrap a `FACILITY_WIN32`
  HRESULT (`code & 0xFFFF0000 == 0x80070000`) to
  `from_raw_os_error(code & 0xFFFF)`; see `io_error` in
  `sniff/lib/src/filesystem/query/identity.rs`.
- **Open handles block delete and rename.** A live `File`, temp dir, mmap, or
  child makes cleanup assertions fail on Windows only; drop before asserting.
  Even with owned handles closed, a concurrent reader or host scanner can make
  `MoveFileExW(REPLACE_EXISTING)` fail transiently with `ERROR_ACCESS_DENIED`
  or `ERROR_SHARING_VIOLATION`. Retry those two for a short bounded interval,
  keep the replacement atomic, and never delete the destination first.
- **A delete refused because the file is open is os error 32 with an
  uncategorized `ErrorKind`.** Match `raw_os_error() == Some(32)` under
  `cfg(windows)`; no `io::ErrorKind` matches it. SQLite opens its database,
  `-wal`, and `-shm` without delete sharing, so this is how deleting an open
  DMLS index store fails (`dmls/src/index_store/location.rs`). Unix unlinks
  the same open files and the holder keeps writing to an orphan, so a delete
  failing is a liveness test on Windows only; the store uses a lock file.
- **`File::set_modified` needs a write handle.** Through a handle opened
  read-only it fails with os error 5; open with `.write(true)` first
  (`index_store::touch_mtime`).
- **`std::fs::rename` and `tempfile::persist` differ against open readers.**
  Std opens files with `FILE_SHARE_DELETE`, so `std::fs::rename` over a
  destination held by such a handle succeeds, while
  `NamedTempFile::persist` fails with error 5. A holder without delete sharing
  (CRT `_wopen`, editors, scanners) blocks both with error 5, as does an open
  file inside a directory being renamed. Prefer `std::fs::rename` plus the
  bounded retry above.
- **Don't mix `tempfile`'s `TempPath` with your own rename.** After
  `std::fs::rename(&temp_path, dest)`, `TempPath::keep()` fails with os
  error 2 on Windows only: it clears the temporary attribute on the old path,
  which is gone. Stage under a unique name with plain `std::fs` instead; a
  content-addressed store can treat a refused replace as success when the
  destination already exists (`biscuit-visualized` `FileCache::store`).
- **A named pipe's name briefly outlives its dropped server.** The kernel
  cancels the pending `ConnectNamedPipe` asynchronously, so a client opening
  the name just after shutdown can connect and then fail mid-RPC with
  `Unknown`, `Cancelled`, or `Unavailable`. Unix unlinks a socket
  synchronously. The rendezvous daemon's `wait_released` polls until the name
  resolves `NotFound`. To reproduce a one-OS flake, run its test binary many
  times in parallel (`--exact`), not nextest once.
- **Dropping a Tokio `NamedPipeServer` can leave its client hanging.** If a
  client connects after `connect()` was last polled and the server is then
  dropped, mio 1.2 has nothing left to cancel, and on processing the late
  completion it starts a new read that keeps the instance open. The client
  waits forever and the name answers `ERROR_PIPE_BUSY` until the process ends.
  Call `disconnect()` on the waiting instance before dropping it
  (`impl Drop for Listener` in `observed-mqtt/lib/src/ipc/windows.rs`).
- **A pipe's name lives until its last open instance closes**, so after the
  listener is gone a new client gets `ERROR_PIPE_BUSY`, not `NotFound`, while
  any accepted client is still being served. A Unix socket's name goes with
  the listener. A shutdown test must not wait for the name to vanish before it
  ends the open calls.
- **Killing `git` at a deadline leaves the real git running.** `git.exe` on
  `PATH` is a launcher for `mingw64\bin\git.exe`, which runs the transport;
  `Child::kill` ends only the launcher. The orphans hold the stderr pipe (a
  reader waiting for EOF blocks) and their working directory (which then
  cannot be deleted). `taskkill /T /F /PID <pid>` releases everything, under
  SSH too, or spawn the real `git.exe` directly (as `worktree::git::command()`
  does) so `Child::kill` means what it says. On Unix the pipe half is fixed
  with `process_group(0)` and a negative-PID `SIGKILL`.
- **The main thread gets a 1 MiB stack.** Symptom: a spawned binary dies with
  `0xC00000FD` (`STATUS_STACK_OVERFLOW`, `code=-1073741571`) and empty stderr,
  Windows only, because large debug-build frames overflow a call chain that
  fits Unix's 8 MiB. Reproduce on macOS with `(ulimit -s 768; <binary> …)`.
  Fix it in the binary's `build.rs` with `cargo:rustc-link-arg-bin(s)`
  (`/STACK:<bytes>` for msvc, `-Wl,--stack,<bytes>` for gnu), as
  `claudine/cli`, `darkmatter/cli`, `sniff/cli`, and `schematic/gen` do
  (`schematic/gen`'s catalog assembly overflowed even for `generate --api
  gitea`). It covers the main thread only; spawned threads keep Rust's 2 MiB
  default.
- **A deep-recursion test can overflow only on native Windows although it
  runs on the same 2 MiB test thread everywhere.** Debug x64 MSVC frames are
  larger than macOS arm64 frames (the darkmatter `as_markdown` depth-limit
  test measured 120,352 bytes per level on `build-win-native` against
  112,224 on macOS), so a chain that fits on macOS aborts with
  `0xC00000FD`. Measure rather than guess: print a local's address at the
  recursive entry (`std::hint::black_box(&probe) as *const u8 as usize`) and
  run `just cross-check <pkg> --os windows --no-capture <test>`; the
  difference between consecutive lines is the per-level cost. On macOS,
  `lldb` frame SPs give each function's share. In a debug build every
  temporary keeps its own slot, so shrink the frames on the chain by moving
  code that is not live across the recursive call into `#[inline(never)]`
  helpers and boxing large values held across it; never raise the stack.
- **Ctrl+C in Claudine goes through one process-wide
  `SetConsoleCtrlHandler` handler** accepting `CTRL_C_EVENT` and
  `CTRL_BREAK_EVENT`; its force-exit rung exits `130` via `ExitProcess`. A
  test delivers a press as `CTRL_BREAK_EVENT` to a `CREATE_NEW_PROCESS_GROUP`
  child or as ETX typed into a pseudoconsole (see the inherited-ignore trap in
  [windows-console.md](windows-console.md)). Details: the claudine skill's
  `topics/signal-handling.md`, "Windows parity".
- **Template commands cannot use `cmd.exe` builtins.** Claudine's
  template-mode commands resolve a native executable, and `echo` has none on
  a hermetic fixture `PATH`, so `shell: 'echo {{ value }}'` fails on Windows
  while macOS finds `/bin/echo`. Use the `claudine-argv-recorder` binary
  (copied as `argv-recorder.exe`) and assert its recorded argv. A literal
  frontmatter `$(mkdir ran)` run by the `claudine` binary fails the same way
  (`ShellExpansionError: command not found`) even though the same command
  passed in-process with `pre_approved_commands`. Use the recorder for a CLI
  sentinel command too. Do not add an interpreter fallback.

## Windows PowerShell 5.1 scripts

The repository's Windows sweep scripts target `powershell.exe` (5.1, .NET
Framework), but an SSH session to `BUILD_WIN` opens PowerShell 7. Run a 5.1
script there as `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy
Bypass -File <script>`, or a 7-only construct passes and 5.1 fails later.
To run `scripts/test-sweep-windows.ps1` there, `scp` every top-level file of
`scripts/` into one fresh `$env:TEMP` directory, not only the `.ps1` files the
suite dot-sources: it copies its whole directory as the shipped scripts, and
its remote-loader and preflight cases read `windows-sweep-remote.ps1` and
`storage-preflight.sh` from it, failing with "Could not find file" otherwise
(2026-12-02). Remove that directory afterwards.
Traps 5.1 sets that 7 does not (found 2026-12-01 writing
`scripts/windows-sweep-scope.ps1`):

- `@($list)` over an empty `System.Collections.Generic.List[object]`, and
  `@($ordered.Values)` over an `OrderedDictionary`, throw "Argument types do
  not match"; so does `@($listA) + @($listB)`. Use `$list.ToArray()`, copy
  `Values` with `CopyTo`, or loop over each collection.
- Raw `System.IO.FileSystemInfo` objects (from `GetFileSystemInfos()`) have
  no `PSIsContainer`; that property is added by the FileSystem provider. Test
  `-is [System.IO.DirectoryInfo]`. Under `Set-StrictMode` the missing property
  throws.
- `JsonReaderWriterFactory.CreateJsonReader` ignores content after the first
  JSON value, so trailing garbage loads cleanly; check what follows the
  document yourself.
- A static .NET method that throws reaches PowerShell as a
  `MethodInvocationException`; `catch [System.ComponentModel.Win32Exception]`
  does not match it. Catch the wrapper and inspect `InnerException`.
- `$error` is an automatic variable; assigning a result to it in a test hides
  the failure history instead of holding your value.
- `$x = if ($c) { @($a) } else { @() }` assigns `$null`, not an empty
  array, when the empty branch runs; a `[string[]]` parameter given that
  value is `$null`, and `.Count` on it throws under `Set-StrictMode`. Branch
  on the call instead of the value (found in `windows-sweep-policy.ps1`).
- Key an `OrderedDictionary` with strings. An integer-typed key such as a
  volume serial (`UInt64`) can bind to the positional `this[int]` indexer.
- `Export-ScheduledTask … | Out-String` appends a CRLF to the task XML; take
  it with `[string](Export-ScheduledTask …)` when you will hand it back to
  `Register-ScheduledTask -Xml` or compare it (found in
  `windows-sweep-schedule.ps1`).
- A function defined inside a test scope shadows a ScheduledTasks cmdlet
  (`Register-ScheduledTask`, `Get-ScheduledTask`, …) for dot-sourced module
  functions called from that scope, so a fixture can stub the scheduler
  without touching the real Task Scheduler.
- `Get-ScheduledTask -TaskName X` (with or without `-TaskPath`) and
  `Unregister-ScheduledTask -TaskName X` enumerate every task first: about
  1 s each on `BUILD_WIN` with 261 tasks, so three of them blew a Level 1
  case's budget. A keyed `Get-CimInstance -CimInstance` on
  `MSFT_ScheduledTask` (`TaskName`, `TaskPath`) takes about 30 ms, and
  `Unregister-ScheduledTask -InputObject` about 60 ms. A raw instance's
  `State` is an `Int32` until the `ScheduledTasks` module is imported, then
  reads `Ready`; absence is the `ObjectNotFound` category either way
  (measured 2026-12-02, `Get-SweepScheduledTask` in
  `windows-sweep-schedule.ps1`).
- Under .NET Framework, `[System.IO.Path]::IsPathRooted` throws
  `ArgumentException` for a path holding a character such as `|`, while
  `Test-Path -LiteralPath` on the same path writes a non-terminating
  "Illegal characters in path." error and returns `False`. Guard a check of a
  path read from another program (a scheduled task's `Execute`, for example)
  so it reports the path instead of failing the whole reader (2026-12-02,
  `Get-SweepLauncherBlocker` in `windows-sweep-schedule.ps1`).
- Over Windows OpenSSH, `[Console]::In.ReadToEnd()` in a
  `powershell.exe -EncodedCommand` receives the client's piped stdin whether
  the login shell is PowerShell or `cmd.exe`; the encoded command itself must
  stay under `cmd.exe`'s 8,191-character line (`scripts/sweep-host.sh`
  checks this).
- An elevated SSH session lists a directory carrying an explicit
  `icacls /deny (RX)` ACE for its own user, so a fixture cannot produce an
  unreadable directory that way on this rig. Probe whether the deny took
  effect before asserting on it.
- A write that fails after a successful open, as one to a full volume does,
  needs no admin rights or small disk: open the file from the test with
  `[System.IO.File]::Open($path, "Open", "ReadWrite", "ReadWrite")` and call
  `.Lock(0, 1TB)` on it. The process under test still opens the file for
  append, and each write then fails with "The process cannot access the file
  because another process has locked a portion of the file." An exclusive
  (`FileShare.None`) handle instead makes the open itself fail. `Tee-Object
  -Append` terminates its pipeline, and the producer feeding it, on such a
  write (measured 2026-12-02 on `build-win`, 5.1; `scripts/test-sweep-windows.ps1`).

## POSIX tools shadowed on PATH inside recipes

**Symptom.** `just init` on native Windows prints `Missing build dependencies
(cc linker not found)` and `Could not detect package manager`, or a recipe
reports `unrecognized host OS 'Windows_NT'`. Seen on `build-win-native`
2026-11-01 after `uutils.coreutils` 0.12.0 was installed through WinGet.

**Cause.** WinGet puts uutils' `uname.exe`, `env.exe`, `sort.exe`, `cat.exe`,
... in `%LOCALAPPDATA%\Microsoft\WinGet\Links`, which there sorted ahead of
`C:\cygwin64\bin`. A non-login Cygwin or Git Bash keeps the Windows PATH
order, so `uname -s` printed `Windows_NT`, every `MINGW*|MSYS*|CYGWIN*` case
missed, and recipes fell into their Linux branch. uutils `cat` also cannot read
`/proc`. The same trap applies to scoop shims, a `cargo install`ed coreutils,
and `System32`'s `find.exe`/`sort.exe`.

**Rule now in place.** `just/shell.just` (imported by `just/devops.just`, so
by every area justfile; `just check-canonical` fails an area that runs bash
without it) exports, on Windows only, a PATH with the recipe bash's own bin
directory first. The directory comes from `/proc/$$/winexename` in a
Windows-only load-time backtick. Scripts that add a tool-manager directory
(WinGet `Links`, Cargo's `bin`) **append** it; `ensure-ci-tools.sh` and
`ensure-host-tools.sh` used to prepend `WinGet\Links` and reintroduced the
problem even after the recipe PATH was fixed. On Linux, macOS, and WSL the
exported PATH is identical to the inherited one.

**Facts that shaped it (all verified on `build-win-native`):**

- **BASH_ENV does not work for linewise recipes over SSH.** Cygwin's bash is
  built with `SSH_SOURCE_BASHRC`: a `bash -c` with `SSH_CLIENT` set and
  `SHLVL` < 2 sources `/etc/bash.bashrc` and `~/.bashrc` and returns without
  reading `BASH_ENV`. Every linewise recipe on a rig is that shell. Shebang
  recipes run a script, not `-c`, and do read `BASH_ENV`. This SSH bashrc path
  is also why the `env CYG_SYS_BASHRC=1` prefix in `set shell` is needed.
- **`just` resolves the `set shell` program from its own inherited PATH,** not
  from an exported PATH, so the bare `env` can still be uutils' `env.exe`
  (confirmed through the Windows parent process of the recipe's `bash.exe`). It
  is harmless as a launcher: it sets one variable and finds `bash` through the
  exported PATH.
- **`just` 1.59's `which()` needs the unstable `set lists`,** so it cannot
  locate bash. An `if os_family() == "windows"` branch's backtick is not
  evaluated on other OSes, so a Windows-only backtick costs Unix nothing.
- **`/proc/$$/winexename` has no trailing newline:** `read` assigns it but
  returns 1, so a `set -e` shell needs `|| true`. Under Git Bash's
  `bin\bash.exe` launcher it reads `...\Git\bin\..\usr\bin\bash.exe`.
- **Cygwin collapses `\\` in a command line from a native parent.** `just` is
  native, so a recipe line or backtick holding `\\` reaches bash with `\`.
  Write Windows-path manipulation without backslashes (`${exe%?bash.exe}`).
- **Nested `just` → Cygwin bash → `just` → bash corrupts the console mode.**
  Cygwin switches the console between its own mode and a native mode around
  every native child, and an inner bash restores a mode captured while the
  outer one held it. Probed by sampling `GetConsoleMode` from a hidden
  console: a nested failing recipe leaves input mode `0x0` (no line input or
  echo), and at the end of a full `just test` the output mode dropped to
  `0x0` as the bash layers exited. That is exactly when native `just` prints
  `error: recipe … failed`, so the line shows raw `←[1;31m` escapes and `◙`
  for its newline while bash's own `echo -e` colors (Cygwin interprets them)
  look fine. Shared test recipes call internal recipes with `just --quiet`
  so only the top-level `just` prints that line; plain conhost runs of
  `_record_slow_tests` alone keep output at `0x7`, so reproduce with the full
  chain, not a single step.
- **`kill -0 <pid>` from Rust asks about a Cygwin pid, not a Windows one.**
  On a host with Cygwin or Git Bash on `PATH`, `Command::new("kill")` runs
  their `kill`, which reads its argument as a Cygwin pid, so every live
  native process looked dead. The terminal harness's stale-pane sweep used it
  and, at `-j 6`, killed the WezTerm panes of the Level-2 tests running
  beside it ("no such pane", captures failing, commands vanishing). Ask the
  kernel (`OpenProcess` + `GetExitCodeProcess`, `biscuit-test-harness`'s
  `process_is_alive`); `ERROR_ACCESS_DENIED` from `OpenProcess` still means
  the process exists.
- **A Windows path typed into a Cygwin bash pane** loses its backslashes
  unquoted (`C:\Users\x` runs as `C:Usersx`). Quoted, `C:\…` opens as a file
  argument (`cat 'C:\…'`) but is "command not found" as the command word;
  `C:/…` works in both places under Cygwin and Git Bash. Spell pane commands
  with `biscuit_test_harness::shell_path`.
- **Typing into a Cygwin bash pane with readline on is superlinear in the
  line's length**: under ConPTY, readline redraws the line for every
  character. In a WezTerm pane 65 characters took 0.49 s, 167 took 1.75 s,
  and 317 took 5.8 s, while `md` itself ran in 0.4 s; a test typing a few
  long `md` lines crossed nextest's 30 s limit. With `bash --noediting` the
  same lines took 0.05 s and 0.16 s (600 characters, 0.25 s), so the harness
  starts its interactive bash with `--noediting` on Windows. Bracketed paste
  is no cure: a pasted line plus Enter was slower than typing (0.66 s).
- **Every process a Cygwin pane starts costs 0.05–0.15 s, more under
  parallel load** (`rm`, `clear`, `/usr/bin/printf`). Prefer builtins on a
  hot path; the harness's `CLEAR_SCREEN` is `printf` of the bytes `clear`
  writes.
- **`wezterm cli` without `--no-auto-start` starts a mux server when it
  cannot reach one.** That server inherits the client's stdout and stderr
  pipes, so a harness reading them to EOF hangs until its timeout, and it
  binds the default `sock` path, displacing the developer's own mux. The
  harness passes `--no-auto-start` on every client; a manual probe should
  too.
- **`/etc/bash.bashrc`'s `CYG_SYS_BASHRC` crash** appears for any `bash -eu -c`
  started over SSH without that variable, so ad hoc probes on the rig need it
  too.
- **Fixing detection exposed a kache path that a shadowed `uname` had hidden.**
  With a real `uname`, the ReFS `B:` drive qualifies for kache. `_ensure-kache`
  then warned that the store differed from the pin, and kache stayed off
  (init still succeeded). The cause: kache 1.2.2 on Windows reads
  `~/.config\kache\config.toml` (`%USERPROFILE%\.config\kache\config.toml`),
  while the recipe wrote the pin to `%APPDATA%\kache\config.toml`. Confirmed
  on `build-win-native` 2026-11-01 with a clean install: one `kache.exe`
  (1.2.2) and no daemon running. kache honors `XDG_CONFIG_HOME` there, but
  ignores `HOME` and `USERPROFILE` overrides because it asks Windows for the
  profile. `scripts/kache-host.sh config-path` now uses
  `$XDG_CONFIG_HOME`, else `$(cygpath -m -F 40)/.config`, and is the only
  place that path is computed.
- **Activation then failed four more times on Cygwin, each a native-program
  boundary** (all fixed in `scripts/kache-host.sh` and `_ensure-kache`):
  - A `/cygdrive/c/...` path given to the Windows `python3` (which
    `ensure-ci-tools.sh` puts behind `/usr/bin/python3`) is read as
    `C:\cygdrive\c\...`: the store pin landed in a stray
    `C:\cygdrive\c\Users\ken\.config\kache\config.toml`, and
    `~/.worktree.json` read as unreadable. Git Bash converts such arguments for
    native programs; Cygwin does not. Paths handed to native programs use
    `cygpath -m` (`C:/...`), which Cygwin and MSYS shell tools accept too.
  - Cygwin's `$HOME` is not the Windows profile (often `/home/<user>`), so
    `${CARGO_HOME:-$HOME/.cargo}` can name a Cargo home Cargo never reads.
    `kache-host.sh cargo-home` and `user_home` (`cygpath -m -F 40`) replace it.
  - A Windows `python3` writes `\r\n`; the `\r` survives `$(...)`, so
    `'B:/kache'` compared unequal to `'B:/kache'` and the daemon read as not
    running (`yes\r`). `kache-host.sh` wraps `python3` to strip it on Windows.
  - `stat -c %d` and the drive-letter filesystem check described a symlink,
    not its target: `C:\Users\ken\wt -> B:\coding\wt` read as another
    device and as NTFS. `stat -L` and `readlink -f` fix both, on every OS.
- **kache does block-clone on ReFS** even though `kache doctor` reports
  "reflinks unsupported on this filesystem" from its staging check: a
  clean-and-rebuild probe on `B:` restored 74% of bytes without copying, and
  the restored `.rlib` was writable with no hard link into the store, so
  rebuilding over it worked.

**Reproducing.** `build-win-native`'s own PATH already puts `WinGet\Links`
first. Build a scratch shared clone as [build-hosts.md](build-hosts.md)
describes, then run `just _ensure-build-deps` from PowerShell. To check which
`uname` a recipe gets, run a recipe line `echo "$(command -v uname) $(uname -s)"`.

## Current-directory locks

- **A process's current directory cannot be deleted, moved, or renamed**
  ("being used by another process"). Unix has no such lock, so code that
  removes a directory the user may stand in is untested until it runs here.
- **Which holders lock the directory:**

  | Holder | Locks? |
  |---|---|
  | Any process *launched* with it as working directory (a terminal tab, `Start-Process -WorkingDirectory`) | Yes |
  | cmd.exe after `cd /d` | Yes |
  | Windows PowerShell after `Set-Location` | No: the location is not the Win32 current directory |
  | Git Bash (MSYS) after `cd` | No |
  | A `FileSystemWatcher` (Explorer, editors) | No |

- **Children start in PowerShell's *location*,** so a `wt.exe` or `git`
  launched from a PowerShell standing in the directory holds it. A tool that
  deletes it must first `std::env::set_current_dir` out and address the
  repository with `git -C`.
- **Releasing a PowerShell lock takes both** `Set-Location` and
  `[Environment]::CurrentDirectory = …`.
- **`git worktree remove` fails late.** With the directory held it exits 255
  ("Permission denied") *after* deleting every file and the worktree's
  metadata; only the empty directory remains. Check for the lock first.
- **Detect the lock without side effects** by renaming the directory to a
  sibling name and straight back. It fails on the first rename exactly for
  current-directory holders and open files, and is cheap even for large trees.
- **A test's lock holder must be spawned directly.** `cmd /C "ping …"` then
  `kill()` kills only `cmd`; `ping` keeps the directory and the inherited
  output pipe, so nextest waits out its full run. Spawn the holder itself with
  `current_dir` and null stdio (`worktree/lib/src/remove/mod.rs`,
  `worktree/cli/tests/powershell_wrapper_exec.rs`). A windowless way to get
  a "window launched inside the directory" is a ConPTY child
  ([windows-console.md](windows-console.md)).
- **The holder takes its directory handle after `spawn` returns,** so a usage
  query right after `spawn` can find nothing under load. Pipe the holder's
  stdout and read its first byte before querying
  (`remove::usage::tests::a_real_query_names_a_process_working_in_the_checkout`).
  On Unix the directory is set before `spawn` returns.
- **A directory rename denied by use looks like a permission error.** With
  `SetFileInformationByHandle(FileRenameInfo, ReplaceIfExists = FALSE)` (ReFS
  and NTFS), the `DELETE` open always succeeds; the rename then fails with
  `ERROR_ACCESS_DENIED` (5), not a sharing violation, for any open file in the
  subtree (even with `FILE_SHARE_DELETE`), a subdirectory handle, or a child's
  cwd. A handle on the directory itself or a `ReadDirectoryChangesW` watch on
  it or its parent does not block it, and the tested ACL denies did not either,
  so a 5 almost always means "in use" but cannot prove it. Without
  replacement, an existing destination gives 183 and a cross-volume move 17;
  `std::fs::rename` instead **replaces** an existing empty directory or file.

## Removing a link without touching its target

- **A junction or directory symlink is not `is_dir()`.** `symlink_metadata`
  reports it as a symlink, so code that picks `remove_file` versus
  `remove_dir` from `is_dir()` calls `remove_file`, which fails with
  `ERROR_ACCESS_DENIED` (5) and looks like a permission problem. Check
  `MetadataExt::file_attributes() & FILE_ATTRIBUTE_DIRECTORY` (0x10) and use
  `remove_dir`, which removes the link entry and never its target
  (`worktree/lib/src/remove/lifecycle.rs`, `remove_link`). macOS and Linux
  pass either way, so only the Windows cross-check catches it.

## Directory change notifications

Measured with `wt remove`'s former `ReadDirectoryChangesW` adapter (removed
2026-10-23 with the rest of its activity watcher) on `build-win-native`:

- **Overflow is a zero-byte completion, not an error.** Treat it and
  `ERROR_NOTIFY_ENUM_DIR` as lost coverage, and any other completion error
  as the watch ending; a watcher that drops either cannot tell coverage
  was lost.
- **A watch follows its directory across a rename,** so its paths keep the
  old name. A recursive watch on the parent reports both names.
- **Delivery is FIFO per handle:** a marker after 2,000 creates arrived last.
- An open `FILE_SHARE_DELETE` watch does not leave a deleted directory
  delete-pending (its read completes with an error), but close the handle
  first anyway (`wt`'s `release_admin`).
- **The action is ambiguous.** `FILE_ACTION_MODIFIED` covers content,
  attributes, and timestamps; a move between two directories of a recursive
  watch is `REMOVED` plus `ADDED`; only a same-directory rename is
  `RENAMED_OLD_NAME`/`RENAMED_NEW_NAME`.
- **ReFS differs from NTFS.** A rename onto an existing file (Git's
  `index.lock` → `index`) is the source's `REMOVED` plus the target's
  `MODIFIED`. A directory deleted with POSIX semantics
  (`std::fs::remove_dir_all`) raises **no notification**; never infer it still
  exists. `ReadDirectoryChangesExW(…, ReadDirectoryNotifyExtendedInformation)`
  fails with `ERROR_INVALID_FUNCTION` (1) on ReFS, so a watcher has no entry
  types there and must say "unknown".
- **On `build-win-native`, temp is NTFS `C:` and checkouts are ReFS `B:`.**
  To exercise `B:`, put the fixture under `env!("CARGO_MANIFEST_DIR")`
  (`on_refs_a_directory_removed_with_posix_semantics_is_not_reported` runs
  only there).
- **Overlapped reads belong to the issuing thread;** Windows cancels a
  thread's I/O when it exits, so issue each read on the thread that waits.
- **A watcher must never open what it watches, not even to stat it.** A
  half-millisecond `symlink_metadata` inside the tree made concurrent
  directory renames fail with 5 (3 of 300 under load, 0 without the watch).
  Take the type from `FILE_NOTIFY_EXTENDED_INFORMATION.FileAttributes`
  (`ReadDirectoryChangesExW`, NTFS only) instead.

## A refused loopback connect takes about 2 seconds

On macOS and Linux, connecting to a closed `127.0.0.1` port fails with
`ECONNREFUSED` at once. Windows answers the RST by retrying the SYN, and
reports `WSAECONNREFUSED` only after about 2 s. A test that dials a "just
freed" port to get a refusal therefore races any timeout of 2 s or less, and
on Windows sees the timeout instead of the refusal (schematic-schema's
`query_secret_is_absent_from_every_dial_error` got `HandshakeTimeout(2s)`).
Give such a dial a budget well past 2 s (10 s costs nothing, since the
refusal ends it), or assert on a live listener that rejects instead.
For an offline proxy fixture that only needs a transport error, Winsock
reports `http://127.0.0.1:0` as an invalid destination immediately, but
WSL2's mirrored networking drops that SYN and waits out the timeout
([wsl.md](wsl.md#a-closed-loopback-port-never-refuses)). A live listener that
accepts and closes each connection fails fast on every OS.

## Pushing from native Windows

Git runs every hook through its bundled `sh`, so the pre-push launcher
(`.githooks/pre-push`) works the same whether `git push` starts from Git Bash
or PowerShell; it only `cd`s to the top level and `exec`s `cargo run … --bin
ci-push`. What differs is around it:

- **Both entry shells are supported and tested.** `launcher::windows_git_bash_…`
  pushes through `bash.exe -c`, `launcher::windows_powershell_…` through
  `powershell.exe -NoProfile -NonInteractive -Command`, in `auto` and
  `strict`, from a checkout path with a space and `ü`. A missing shell fails
  those tests rather than skipping them. A Git Bash ancestor can still hit the
  `0xC0000005` local-transport crash above; confirm a Git Bash-only failure
  from PowerShell before diagnosing it.
- **Python is picked by running it.** `ci-push` probes `python3`, then
  `py -3`, then `python` (3.10+, 2 s each) and hands the winner to every
  helper and to `just ci-local` as `BISCUIT_CI_PYTHON` plus a NUL-separated
  `BISCUIT_CI_PYTHON_ARGS_FILE` (`-3` for `py`). An App Execution Alias stub
  or Cygwin shim fails the probe and is skipped. Only `.exe` names are found
  on `PATH`: a `.bat`/`.cmd` would re-parse arguments through `cmd.exe`.
- **Children are owned through a kill-on-close Job Object.** A child is
  created suspended, assigned, then resumed, so no grandchild escapes. Where
  the session's own Job forbids nesting (some SSH sessions), the child runs
  without the Job and cancellation ends only that child.
- **Committed-tree reviews use a temporary linked worktree**
  (`ci-push-review-<pid>-<random>` under `%TEMP%`), removed with no repository
  handle left open so the directory can be deleted. A force-killed `ci-push`
  can leave the directory and its worktree record; `git worktree prune` clears
  the record once the directory is gone.

## The `windows-latest` leg

Leg size, timing, and excluded `#![cfg(unix)]` binaries are in
[ci-runners.md](ci-runners.md). Sniff runs its L1 group one process at a time
there (`sniff-windows-l1` in `.config/nextest.toml`) because overlapping
host-network detections fail the test process.

- **Malformed bytes with an audio extension still reach host playback.**
  Playa accepts a recognized extension when header detection fails, then
  falls back to installed host players, so a "bad `.wav`" fixture depends on
  the runner's players. Failure fixtures use an unrecognized extension and
  assert rejection before any backend is reached.

## Compile evidence from macOS

The `just check-windows` recipe and the GNU-not-MSVC rule are in the
`rust-testing` skill's `tiers-and-gating.md`. Traps beyond it:

- `x86_64-pc-windows-gnu` can vanish after a toolchain change; re-run
  `rustup target add x86_64-pc-windows-gnu`.
- `blake3` fails on that target with `cc-rs: failed to find tool "ml64.exe"`
  (its SIMD assembly needs the MSVC assembler). Anything enabling
  `biscuit-hash`'s `blake3` feature inherits this (`repo-deps` does); check
  such `#[cfg(windows)]` code with a throwaway probe (below).
- `evidence-client` (anything reaching `ring`, through its R2 TLS stack)
  fails the same check because `ring`'s build script needs a mingw C
  compiler this host lacks. Use the probe below for its `#[cfg(windows)]`
  code, or `just cross-check evidence-client --os windows` for real evidence.
- A probe crate created under `/tmp` resolves a different default toolchain
  that lacks the Windows target; name the repository's pinned toolchain
  (`cargo +<rust-toolchain.toml channel>-aarch64-apple-darwin check ...`).
- Crates reaching `duckdb-sys` (rendezvous-daemon and its dependents)
  overflow mingw's COFF section limit; `check-windows` sets `-Wa,-mbig-obj`
  and a separate target dir, and claudine-cli gates the daemon dev-dependency
  on `cfg(not(all(windows, target_env = "gnu")))`.
- A `rustc-wrapper = "kache"` setting leaks into `cc-rs` and breaks every C
  build for the cross target (set `RUSTC_WRAPPER=""`), and kache's read-only
  artifacts need their own `CARGO_TARGET_DIR`. Per-host kache policy is in
  `docs/kache-strategy.md`.
- **Throwaway probe:** for a `#[cfg(windows)]` file the workspace graph cannot
  reach, copy it into a scratch crate with `windows` and `tokio`, stub its
  seams, and `cargo check --target x86_64-pc-windows-gnu`. It validates Win32
  signatures in seconds, not runtime behavior.
- **Clippy can be red only on Windows.** `PathBuf`/`OsString` is 32 bytes
  there versus 24 on Unix, so an error enum holding paths can cross the
  workspace `large-error-threshold` (`clippy.toml`, measured on Unix) for
  `result_large_err` on Windows alone. Box or `Arc` the large cause in that
  variant rather than raising the limit; if errors are classified by
  downcasting `source()`, the downcast must name the wrapper. Where a public
  error shape cannot change, allow the lint under `cfg(windows)` as
  `claudine/lib/src/lib.rs` does. `cfg`-dependent lints also appear only here:
  `dead_code`/`unused_mut` on items only `#[cfg(unix)]` code uses, and
  `needless_return` on a `#[cfg(windows)]` block that becomes the tail once its
  sibling is compiled out.

A cross-compile is compile evidence only. Behavioral evidence comes from
`just cross-check <pkg> --os windows` or the `windows-latest` leg.
To narrow that run, pass nextest's positional filters
(`just cross-check sniff --os windows windows_shells git_program`, OR-ed).
An `-E 'test(…)'` expression fails at once with `syntax error near
unexpected token '('`, because the recipe re-parses its arguments in a shell.

## Inspecting another process's handles

An SSH session on `BUILD_WIN` is elevated (High integrity, SeDebugPrivilege),
so handle and permission results taken over SSH overstate what a normal user
sees; use a filtered Medium-integrity token or a desktop session.

Files created by a native process in that elevated session have
`Administrators` (`S-1-5-32-544`) as their owner instead of the process user's
SID: the elevated token's default owner is that group. Restricting the DACL
does not change the owner, so a writer that then requires user ownership
rejects its own new file (evidence-client's authority cache, operations
journal, and secret files did, 2026-11-26). The same tests **pass when started
from Cygwin `bash`**, which is what `just` recipes and `cross-check` use there:
Cygwin sets its token's default owner to the user and child processes inherit
it, so only a run started from PowerShell reproduces the defect.

- **Fix it at creation.** Name the owner with the DACL (`O:<user sid>D:P(…)`)
  and set `OWNER_SECURITY_INFORMATION` after the DACL, as
  `evidence-client/lib/src/config.rs`'s `acl::restrict` does; a process may
  always make its own token user the owner, so no privilege is needed.
  `CreateDirectoryW` with that descriptor in `SECURITY_ATTRIBUTES` sets the
  owner at creation (claudine rendezvous's `private_dir.rs`). Do not weaken
  the check on existing files to accommodate a creation error.
- **Test it under any launcher** by making `Administrators` the default owner
  of the test's own process with `SetTokenInformation(TokenOwner, …)`
  (`evidence-client/lib/tests/l1/common/windows_owner.rs`); nextest runs each
  test in its own process, so no other test sees it. The call, and `icacls
  <file> /setowner *S-1-5-32-544`, succeed only in an elevated process.

- **Identity queries on a duplicated disk handle can block indefinitely**
  when the owner has synchronous I/O pending on that file object (for example
  in `LockFileEx`): `GetFileInformationByHandleEx`, `NtQueryInformationFile`,
  `GetFinalPathNameByHandleW`, and `NtQueryObject(ObjectNameInformation)` all
  wait. `CancelSynchronousIo` fails with 1168 because the thread waits on the
  file-object lock, not its own I/O. A synchronous named-pipe server blocks
  name queries the same way. `GetFileType` never blocks and is the only safe
  in-process pre-filter.
- **Run those queries in a helper process.** `TerminateProcess` releases a
  stuck helper promptly without disturbing the owner's lock. A stuck thread in
  your own process cannot be rescued; never terminate it.
- A process's current directory is an ordinary directory handle (access
  `0x100020`) in its handle table; it cannot be told apart from other
  directory handles without reading the PEB.
- On ReFS, `FileIdInfo` is a full 128-bit id and files in one directory share
  the upper 64 bits. Compare `(VolumeSerialNumber, 128-bit id)`; the 64-bit
  `GetFileInformationByHandle` index is not enough.
- `NtQuerySystemInformation(64)` (`SystemExtendedHandleInformation`, not a
  named constant in `windows` 0.62) and `EnumProcessModulesEx` both need a
  size-retry loop (`STATUS_INFO_LENGTH_MISMATCH`); the system snapshot runs to
  megabytes.
- A loaded-module test needs no fixture DLL: hard-link the running test
  executable into the temp tree and start it there. `GetModuleFileNameExW`
  returns a plain `C:\…` spelling while `filesystem::query`'s `matched_paths`
  sit under the verbatim `\\?\` root, so compare against `canonicalize()`.
- `fsutil.exe file setCaseSensitiveInfo <dir> enable` works on
  `build-win-native` once the directory exists; whether `windows-latest`
  allows it is unverified, and the `filesystem::query` case-sensitivity test
  fails rather than skips where it cannot.

## Reading another process's loaded modules

- **`GetModuleFileNameExW` costs about 130 µs per module** because it walks
  the loader list from the head each call (700 ms over 5,300 modules).
  Reading `PEB.Ldr` → `InMemoryOrderModuleList` → `FullDllName` once via
  `NtQueryInformationProcess` takes about 70 ms. A 64-bit reader sees only a
  WOW64 process's 64-bit list.
- **`GetMappedFileNameW` is not the loaded path.** Image sections are shared
  per file, so for a hard-linked DLL or EXE it names whichever link mapped
  first; a prefilter on it missed a hard-linked test child. `\Device\…` is
  not absolute to `Path::is_absolute`; spell it `\\?\GLOBALROOT\Device\…`.

## Asking which processes have a path open

The safe alternative to resolving other processes' handles: open the path
yourself and ask the kernel who holds it.

- **The call:** `CreateFileW(path, FILE_READ_ATTRIBUTES, FILE_SHARE_READ |
  FILE_SHARE_WRITE | FILE_SHARE_DELETE, OPEN_EXISTING,
  FILE_FLAG_BACKUP_SEMANTICS for directories)`, then
  `NtQueryInformationFile(h, …, 47 /* FileProcessIdsUsingFileInformation */)`.
  The result is a `u32` count, then `usize` PIDs from byte offset 8. Start
  with a 4 KiB buffer; every `STATUS_INFO_LENGTH_MISMATCH` retry repeats the
  costly call.
- **It does not hang** where the handle-side queries do (holder in
  `LockFileEx` or synchronous `ReadDirectoryChangesW`), and the open does not
  wake a watcher.
- **No elevation needed** and no other process opened; a non-elevated session
  sees System and other users' holders too.
- **Reports** open files and directories, cwd, loaded DLLs, a running exe,
  share-mode-0 holders, and attribute-only or zero-access holders. **Misses:**
  roll-up to parent directories, the caller's own PID, and holders of a
  delete-pending file (cannot be opened, `0xC0000056`). Long paths need `\\?\`.
- **Cost scales with the system's handle count, not the tree,** and is a few
  milliseconds per call whether or not anything holds the path. Calls scale
  nearly linearly across threads, so walk large trees in parallel and in
  priority order.
- **Sniff ships this** (`filesystem/query/win32_paths.rs`): identity read
  through the same handle with replacements rejected, pointer-aligned
  response storage, at most eight scoped workers, and a holder first seen
  after enumeration reconfirmed through the file side before it gets a
  creation token (otherwise identity-uncertain).
- **Never open a pipe path to probe it.** Even `GetFileAttributesW` on
  `\\.\pipe\…` connects to a waiting server as a client; take the entry type
  from the directory walk. Sniff rejects local, UNC, and GLOBALROOT pipe
  namespaces before root metadata lookup.
- **Restart Manager (`RmGetList`) is worse for the same question:** no
  directory or long-path support, slower per path, and a missing path returns
  success with an empty list.

### Transient system holders and `wt remove`

- **`SearchProtocolHost.exe` briefly opens fresh `%TEMP%` files** even though
  the index scope excludes `AppData`: 40–112 of 216 files in a full
  `worktree-cli` run, first seen 47 ms–1.34 s after creation, each hold
  ~10–17 ms. `attrib +I` on the fixture root did not help. `wt remove`'s
  one usage query (before the question) can land in a hold: Search then
  appears as a program using the worktree, which is a warning, so a
  non-interactive run without `--force` refuses (exit 3). It is rare (2 in
  ~300 runs) but hits users too. `cross-check --os windows` runs from an
  archive under `%TEMP%`, so every test path is exposed there.
- **There is no Search recheck any more** (removed 2026-10-23 with the
  refusal it softened). A deletion that meets a Search hold waits it out
  like any held file. Do not add test retries, `#[cfg]` skips, or slow
  markers for a hold; a test that must not see one passes `--force`, and a
  recurring refusal naming Search is a new finding.
- Before blaming such a holder for a rename that fails with 5, rule out the
  process itself: the query never lists the caller's PID, so an empty list
  points at an in-process handle (see
  [Directory change notifications](#directory-change-notifications)).

## COM lifetime and cpal

- **cpal's WASAPI host caches one process-global `IMMDeviceEnumerator` but
  initializes COM per thread.** When the last COM thread exits, COM unloads
  `MMDevApi.dll` and the next cpal call jumps through unmapped memory:
  `0xC0000005` (Git Bash prints `Segmentation fault`) on the *second* call
  from short-lived worker threads. Pin COM with `CoIncrementMTAUsage` before
  spawning them (`pin_com_for_process` in `playa/lib/src/native_audio.rs`).
- **Diagnose with `cdbX64.exe`** (ships with the WinDbg Store app under
  `%LOCALAPPDATA%\Microsoft\WindowsApps`). Pass commands in a `-cf` file;
  `-c` quoted through PowerShell silently produces nothing. Break on
  `combase!CoInitializeEx`/`CoCreateInstance`/`CoUninitialize` with
  `~.; kc 8; gc`, then `lm u` lists unloaded DLLs.
- **A host with no sound hardware still lists one `SWD\MMDEVAPI` endpoint**
  while `Win32_SoundDevice` is empty; cpal reports no output device and playa
  surfaces that error instead of falling back to host players.

## aws-lc aborting the process on its first random bytes under load

- **Symptom:** `0xc0000409` with empty output (nextest `ABORT`), native
  Windows under parallel load only. A debugger shows `Subcode: 0x7
  FAST_FAIL_FATAL_APP_EXIT`: CRT `abort()`, not a buffer overrun.
- **Cause:** aws-lc (`aws-lc-sys` 0.40, behind reqwest's `rustls`,
  `tokio-rustls`'s `aws_lc_rs`, rustls's default provider) seeds from CPU
  jitter, and its once-per-process jitter setup aborts when health tests fail
  on a saturated CPU. TLS clients hit it first (ClientHello session ID), but
  any aws-lc user is exposed.
- **Numbers:** 25 aborts in 100 stressed runs of four loopback-TLS tests;
  0 in 1,000 with `AWS_LC_SYS_NO_JITTER_ENTROPY=1` (OS generator). That
  variable changes aws-lc's build fingerprint, so a one-off probe rebuilds
  aws-lc twice.
- **Not the cause** (do not retry): reqwest's built-in rustls path, the
  platform verifier, stack size, or the server's provider.
- **Capturing the stack:** run the test binary under `cdbX64.exe -cf
  cmds.txt <test.exe> <name> --exact` with `sxe -c
  ".lastevent;.reload;kc 80;~*kc 40;q" -c2 "<same>" c0000409` and `g`, in 12
  parallel `pwsh -File` loops, stopping at the first log with `Security check
  failure` (not an `.echo` marker: cdb echoes the command file). Static
  functions show as the nearest export. Kill leftovers with
  `Get-Process cdb, <test exe> | Stop-Process`.
- The four loopback-TLS tests in `schematic/runtime/tests/l1/builder.rs`
  carry `#[cfg_attr(windows, ignore = "…")]`; macOS, Linux, and WSL2 run them.
- Sniff's live WAN-IP HTTPS lookup aborted 2 times in 240 runs when 12
  copies ran in parallel, with the same captured stack. Its Windows WAN
  client now selects `ring` with the platform verifier. The L1 detection
  tests seed the WAN cache. `real_detect_network_looks_up_the_wan_ip`
  exercises the live handshake on Windows too.
- For a crate that chooses its own rustls provider, prefer `ring` over
  ignoring the tests: `aws-lc` then never runs, in the tests or in the shipped
  program. Turn off the dependency's default TLS feature, pass `ring`
  explicitly to `builder_with_provider`, and use `ring` for `rcgen` and the
  test server too. `observed-mqtt/lib` does this. `ring` lacks P-521.
- Ordinary parallel test runs on a 12-thread host are enough load to
  reproduce this. Burner threads are not needed. Match only `Security check
  failure` in cdb logs: `c0000409` also appears in the echoed `sxe` line.

## Clippy findings only Windows produces

CI lints on Windows only after the merge, so a clippy failure that exists only
there reaches `main`. Before handing off a change, run
`cargo clippy -p <pkg> --all-targets -- -D warnings` here for every package it
touches. Three shapes recur:

- **`result_large_err`.** `PathBuf`/`OsString` are 32 bytes on Windows and 24
  elsewhere, so an error variant with a `PathBuf` that sits at exactly 128
  bytes on Linux is 136 here. Box the heavy payload (a whole variant's data
  when a downcast must keep working: `SpanParse(Box<SpanParseError>)` with
  `#[error(transparent)]`), not every signature that returns the error.
- **`permissions_set_readonly_false`** on `perms.set_readonly(false)` inside a
  `#[cfg(windows)]`/`#[cfg(not(unix))]` block. It is the correct call there;
  allow it with a reason at that statement.
- **Dead code and unused bindings** in test helpers whose only callers are
  `#[cfg(unix)]`. Gate a test that asserts nothing on Windows as a whole;
  for a helper that already carries Windows branches, use
  `#[cfg_attr(windows, allow(dead_code, reason = "…"))]` instead of deleting
  them.

A related compile error happens only on Windows. On Windows a dependency
(`encode_unicode`) adds `impl FromIterator<Utf16Char> for Vec<u16>`, so
`.map(|s| s.parse().unwrap()).collect::<Vec<u16>>()`, or the same thing
returned as `Vec<u16>`, no longer infers the parse target (E0283/E0284). It
compiles on macOS and Linux. Always write `.parse::<u16>()` when collecting
into `Vec<u16>`.

## Spawning a program from a test

- Windows PowerShell (`powershell`) rejects `--version`, so a generic "does it start" probe
  reports it missing. Probe with `-NoProfile -NonInteractive -Command "exit 0"`.
- A test that needs a command with a side effect cannot use `touch`: Darkmatter runs a command
  without a shell, and the rig has no such program. Copy the `darkmatter-argv-recorder` fixture
  into the fixture `bin` directory, which also records what ran.
- **A `PATH` of shims cannot prove "spawned nothing" on Windows.**
  `Command::new("cargo")` resolves only `cargo.exe`, never a script shim, so a
  shim directory of logging scripts is silently bypassed. The planner's
  prebuilt smoke (`ci-planner/cli/tests/l1/prebuilt_smoke.rs`) instead sets
  `PATH` to an empty directory there: any spawn fails the run, so a passing run
  is the proof. The cold miss, which must reach Cargo, is checked by its
  refusal instead.
