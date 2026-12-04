# kache + sweep config (agreed 2026-07-29, rulings revised 2026-09-09 and 2026-09-23)

Short reference for the decisions. Full investigation and evidence: `kache-sessions.md`;
init-ownership design and measurements: `fixes/2026-09-23-ensuring-kache-support`.

## Repo integration (revised 2026-07-30; kache ownership revised 2026-09-23)

kache is a **per-host** cache whose setup `just init` owns end to end on hosts
whose filesystem earns it. The repository tracks no Cargo wrapper and CI does not
use it. Rationale and measurements: `fixes/2026-07-30-ci-cd-stabilization/plan.md`.

- **Wiring: none tracked.** The earlier design put `[build] rustc-wrapper = "kache"` in a tracked
  `.cargo/config.toml`. That imposed one answer on every contributor's filesystem, hard-failed
  Cargo for anyone without kache installed, and forced five CI legs plus every other workflow to
  *neutralize* the wrapper they had just been given. A tracked wrapper stays forbidden; on a
  qualifying host `just init` writes the activation into `$CARGO_HOME/config.toml` (or the legacy
  `$CARGO_HOME/config` Cargo reads in its place) as the **last**
  step of an ordered, verified sequence (the `_ensure-kache` recipe), never into the repository.
- **The decision is a probe, and `init` runs it.** `_ensure-kache` qualifies the host through
  `scripts/kache-host.sh` — device ids plus clone probes between the candidate store and the
  checkout, never the OS name — and `just kache-status` re-runs that clone check from the store
  `kache doctor` resolves into the checkout and worktree base, failing with the reason when a
  store no longer clones or the worktree-base setting is one `wt` itself refuses. Qualifying: init installs or upgrades kache, writes the user config,
  owns the daemon lifecycle, and activates, in that order. Non-qualifying: init never installs
  kache, names the reason, and reports an existing activation as drift with the undo printed,
  leaving the change to the human.
- **Install: latest, always.** `just install-kache` (what init calls) installs **or upgrades** to
  the latest release via `cargo binstall`; the meets-floor "not reinstalling" skip is gone — the
  floor is a check, not a pin. On a non-qualifying host with kache below the floor, interactive
  init offers a confirmed **binary-only** upgrade (`just install-kache true` — the boolean is
  positional); a non-interactive init stops with an error rather than upgrading or skipping
  silently.
- **Version floor:** `.github/kache-min-version` = **0.23.0**, consumed by the root justfile and
  the maintenance audit. The 0.23 line is the one measured here — the store-resolution precedence
  stack and the daemon `ignore_env` spike both ran on 0.23.1 (`local_store` and `ignore_env`
  themselves arrived upstream in v0.7.0). Hosts track upstream; the repository pins nothing.
- **Store placement: the user config file is the single source of truth** (2026-09-23 ruling).
  init resolves the store through a placement cascade — `kache doctor`'s already-resolved store
  when it sits on the serving device (still pinned in the config: deliberate), else a `kache/`
  directory at the checkout volume's mount point on macOS when writable, else the user cache dir
  when it is on the serving device, else a user-owned directory on that volume; never a root-owned
  mount point — then writes `[cache] local_store = "<path>"` plus `ignore_env = true` into
  `~/.config/kache/config.toml` (`%USERPROFILE%\.config\kache\config.toml` on Windows) via a targeted,
  comment-preserving merge (`scripts/kache-config-merge.py`, validated with `tomllib`, dated
  backup beside the original). The write happens even when the value equals kache's default: the
  pin is deliberate, so a future release changing its default cannot silently relocate the store,
  and every process — interactive shells, the daemon, editors, agents, scheduled jobs — resolves
  the same location. init never moves an existing store's contents; it reports an abandoned
  store's size and leaves deleting it to the human.
- **Store cap:** `just install-kache` seeds `local_max_size = "100GiB"` when a host has no kache
  config (never overwrites). Config path: `$XDG_CONFIG_HOME/kache/config.toml`, defaulting to `~/.config`, on every OS;
  on Windows `~` is the profile folder Windows reports (`%USERPROFILE%`), never Cygwin's `$HOME`.
  kache 1.2.2 does not read `%APPDATA%\kache\config.toml`.
- **macOS hardened runtime strips `DYLD_*`** (measured 2026-09-23). The `cargo binstall` release
  ships with the hardened runtime (`codesign -dvv` → `flags=0x10000(runtime)`), and dyld removes
  every `DYLD_*` variable from a hardened process's environment at launch — kache cannot forward
  what it never sees. From Rust 1.98 on aarch64 the self-contained `rust-lld` links
  `libLLVM.dylib` dynamically and finds it via `DYLD_FALLBACK_LIBRARY_PATH` (which rustup
  exports), so wrapped wasm links died with `dyld: Library not loaded: @rpath/libLLVM.dylib` /
  `error: failed to invoke LLD: signal: 6 (SIGABRT)`. Remedy: `install-kache` re-signs the
  installed binary ad hoc (`codesign --force -s -`) and gates on the env-passthrough probe
  (`scripts/kache-host.sh probe-passthrough`); a source install (`cargo install kache`,
  ad hoc-signed by construction) is the fallback. The re-sign is probe-first so an
  already-re-signed binary is never rewritten needlessly (replacing the binary makes the running
  daemon exit).
- **Sweep:** version-controlled at `scripts/sweep.sh` (four per-root passes + an orphan pass +
  census below), run via
  `just sweep [host|all]`. Use `just install-sweep` to register the local
  schedule. Target hygiene matters with or without a cache.
- **CI: kache removed.** `Swatinem/rust-cache@v2` remains on the legs that still
  compile — the native build owner, `check`, and `lint`. A test tier consumes a
  verified archive and restores no cache at all
  (`fixes/2026-09-12-single-os-compile`). The measured legs
  returned 0–6% hit rates (0.4–2.3% weighted by compile cost, ~2–15s saved) because
  `kache-action@v1` fell back to the GitHub Actions cache, whose entries are immutable and
  branch-scoped, so a store shared by all same-platform area jobs could never accumulate.
  Revisit only with an S3/R2 backend and a measured comparison against a no-kache control.
  No workflow runs `just init` or installs/upgrades kache, and a contract test pins that
  (`tools/test-toolkit/tests/ci_workflow_contracts.rs`); `_ensure-kache` additionally detects a
  CI environment and steps aside, so a future workflow running init cannot fight the runner.
- **Health:** judge with `kache stats`, **not** `kache doctor`.
- **Probe mechanics** (encapsulated in `scripts/kache-host.sh`; both `init` and
  `kache-status` call it): never infer the restore mode from the OS. Confirm cloning **from the
  store to the target directory** — clones never cross volumes, even between two APFS volumes in
  one container. On Linux `cp --reflink=always` fails honestly; on macOS `cp -c` silently falls
  back to a copy and exits 0, so compare `stat -f %d` of the two directories (or measure a `df`
  delta). A probe inside `target/` alone reports "clone" for a checkout kache actually restores
  by copy. On Windows the filesystem type is the answer: **ReFS** clones blocks, **NTFS** restores
  by copy.

## Ruling (2026-09-09; install/activation superseded 2026-09-23)

The filesystem conditions stand — judged on the host by the probe `just init`
runs (`scripts/kache-host.sh`), never inferred from the OS name. What the
2026-09-23 revision changed is who acts on them: install, store placement,
daemon lifecycle, and activation are now **init-owned** on qualifying hosts,
in that order, with activation last; "activation is the host's to perform by
hand" is the superseded part.

| Platform | kache | Condition |
|---|---|---|
| **macOS** | **on when the probe qualifies** | kache installed at or above the floor, and the store and `target/` on the **same APFS volume**, proven by clone probe. Clones never cross volumes: a checkout on a second volume is restored by copy even though both are APFS. |
| **Linux** | **on only when the clone probe passes** | kache at or above the floor, and `cp --reflink=always` from the store to `target/` succeeds. ZFS with block cloning is the expected way to satisfy this; a kernel flag or pool feature alone does not (build-linux has `zfs_bclone_enabled=1` yet the probe fails there, so kache fell back to hard links). Otherwise off. |
| **Windows** | **on only on ReFS** (a Dev Drive) | the probe qualifies by filesystem type. NTFS restores by copy, and the hardlink option is unsafe because Cargo rewrites outputs — on NTFS, off. |
| **WSL** | **off** | ext4 in a VHDX is hardlink mode; the CI guest compiles nothing anyway. |
| **CI** | off | `Swatinem/rust-cache@v2` on every native leg; no workflow runs `just init` or manages kache. |

Two rules that apply everywhere:

- **A `target/` is always wrapped or never wrapped.** In hardlink mode a restored artifact is a
  read-only link into the store, and the next *unwrapped* rebuild fails with
  "output file ... is not writeable" (build-linux, 2026-09-09); in clone mode the failure shape
  cannot occur (a restored artifact is an ordinary writable file), but the rule still guards
  against half-wrapped trees. The standing `cross-check` clones on every build host must stay
  unwrapped, because CI is never wrapped — in the config-file era that means the empty-string
  form `RUSTC_WRAPPER=""` (which Cargo treats as no-wrapper), not merely unsetting the variable:
  code that merely unsets now inherits the wrapper on qualifying hosts.
- **Hosts run the latest kache; the repository states only a floor.** `.github/kache-min-version`
  (`0.23.0`) is the single authority. `just install-kache` — and `just init` on qualifying
  hosts — always target the **latest** release; the floor is a check the recipes apply
  (below-floor on a non-qualifying host: interactive confirm or non-interactive error), never a
  pin.

## Per-host expectations (background, 2026-07-30)

`just init` decides from the probe and acts on it — this table is the
background it acts against, not a substitute for the probe. Run
`just kache-status` (same probe, report side) to see where a host actually
stands, including any drift while active.

The restore mode is a property of the **filesystem**, not the OS, so these are
defaults to start from and not conclusions to skip the probe with:

| Target | Decision | Rationale |
|---|---|---|
| **macOS dev** | On when the probe qualifies | Measured 99.6% warm on the current APFS layout. Other store/target layouts must still prove clone support. |
| **Linux dev** | On when the probe qualifies | ext4 is hardlink mode: store ingestion is a second copy and live `target/` links limit reclamation. btrfs / XFS-reflink are stronger candidates. |
| **Windows dev** | On only on ReFS (a Dev Drive) | NTFS restores by copy; the probe reads the filesystem type and does not qualify NTFS. |
| **WSL2 dev** | Off — ext4 in a VHDX is the canonical negative case | The probe does not qualify; a btrfs/XFS-reflink second VHDX would change that. |
| **WSL2 CI guest** | No | It executes a prebuilt nextest archive and compiles nothing inside the guest. |
| **CI** | Off for now | Keep `Swatinem/rust-cache@v2`. Revisit only with an S3/R2 backend. |

### Two remedies kache suggests that this repo rejects

On a non-clone volume kache prints storage-layout advice offering three fixes.
Only the third is ours:

- `[cache] windows_hardlink = true` — kache itself conditions this on the build
  never deleting or rewriting an object output. Cargo does both, routinely.
- `[cache] storage_layout_advice = false` — silences the signal rather than the
  cause, and the signal is what tells you the volume is one we decided against.
- A ReFS Dev Drive holding store and `target/` together — the supported way to
  make Windows worth activating.

## Future ambitions — kache in Windows CI

Windows legs currently build wrapper-free (Option A). The candidate upgrades, in order of
likely value:

**Option B — manual install + store persistence.** Install `kache.exe` on
Windows via `cargo binstall` (kache ships win32 prebuilt binaries; `kache-action@v1` is the only
piece that rejects Windows), then persist the store across runs with `actions/cache` on
`%LOCALAPPDATA%\kache`. Watch-points:

- GitHub's cache quota is 10 GB/repo — the Windows store needs a small cap (~5–8 GiB), which
  risks LRU churn against a 71 GB full-build working set.
- NTFS is hardlink mode: the store is a real second copy, and save/restore of a multi-GB store
  adds minutes per leg — measure against the compile time it saves.
- If `kache-action` ever ships win32 support, this collapses to deleting the Windows exclusion.

**Option C — S3 remote.** `kache sync --pull`/`--push` (or the daemon) against an S3-compatible
bucket for Windows legs. No 10 GB quota, and the same remote could warm Windows *dev* machines —
kache's designed multi-machine path. Costs: bucket + credentials in CI secrets, and the daemon
is the least-proven part of kache on Windows.

Trigger for revisiting: once hit rates on the Linux/macOS legs (`kache report`) prove the
steady-state win, prototype B on one Windows leg and compare wall time against Option A.

## kache (Mac)

| | |
| --- | --- |
| Version | latest release (0.26.3 at the 2026-09-23 revision); floor **0.23.0** — never run 0.7.x, it was silently write-only |
| Wiring | `~/.cargo/config.toml` → `[build] rustc-wrapper = "kache"` — written by `just init` on qualifying hosts, activation last |
| Store | wherever `kache doctor` says it is (`kache-status` and init both read it from there, never a reconstruction). The user config file is the single source of truth: this host pins `[cache] local_store = "/Volumes/coding/kache"` + `ignore_env = true` in `~/.config/kache/config.toml` (the placement cascade's mount-point rule — a `kache/` directory at the checkout volume's mount point). Relocate by editing that pair, never with `KACHE_CACHE_DIR`: env does not reach every process (the daemon's plist and kache's raw-env version probes keep dripping into the old location), while the config file binds shells, the daemon, editors, and launchd jobs alike. Store resolution, highest priority first: env `KACHE_CACHE_DIR` → user config `local_store` (wins over env when the same file sets `ignore_env = true`) → cwd `kache.toml` (real, lowest-priority, cannot carry the store path or gate env) → kache's built-in default. Above that stack sits the config-file selector: a non-empty `KACHE_CONFIG` makes kache load that file instead of the user config — `ignore_env = true` does not gate it (measured on 0.26.3) — so init leaves the wrapper off, and `kache-status` reports drift, while the init shell or the daemon (`daemon_config_path`) loads another file. An abandoned store may remain at the built-in default — `~/Library/Caches/kache` held 56 GiB at the 2026-09-23 fix; init reports its size, deleting it stays with the human |
| Config | `~/.config/kache/config.toml` (hand-tuned caps and GC policy live here; init's writes are targeted merges that preserve them) |
| Daemon | launchd agent `ninja.kunobi.kache` — installed, started, and restarted by `just init` (strictly after the config write; restart triggers: daemon version ≠ installed binary, or the config file's content changed) |
| Remote | none configured (local-only; daemon therefore optional) |
| Health | judge with `kache stats`, **not** `kache doctor` |

## Run and inspect Cargo sweeps

Run `just sweep` from the repository root to apply this machine's Cargo
cleanup policy. Run `just sweep-status` to compare available space now and
after a sweep, see which passes are expected to free space, and check the
schedule. The report does not remove files. On Linux, WSL, and macOS it
requires Python 3 and estimates savings from allocated blocks, counts each
candidate once, and selects the size cap using the projected space after
earlier passes. On native Windows it uses Cargo artifact sizes. Shared
blocks and snapshots can reduce the actual gain on any platform. macOS
volumes with the same APFS container capacity share a row in the report.
The interactive command shows scan progress and uses terminal styling.
Redirected output stays plain, and `NO_COLOR=1` disables terminal colors.

On Linux and macOS, the manual sweep defaults to the current checkout. To select other roots, run `bash scripts/sweep.sh PATH...`
with Cargo and cargo-sweep on your path. Manual and scheduled sweeps defer
when a build is active. If a directory changes during removal, the sweep
retries once if no build is active.

Pass an SSH destination to run either command on another machine, for example
`just sweep build-win` or `just sweep-status build-win`. Remote commands use
the target host's `$CODING_DIR/rusty-biscuit` checkout, with `~/coding/rusty-biscuit`
as the default. On native Windows, the installed Cargo sweep task can also
provide the checkout path. If those paths are missing, both commands look for
the cross-check clone for this worktree. The target needs the sweep scripts
and noninteractive SSH access. A WSL SSH destination uses the Linux guest's
policy.

Use `just sweep-status all` to preview the local machine and the SSH destinations
set in `BUILD_WIN`, `BUILD_WSL`, `BUILD_MACOS`, and `BUILD_LINUX`.
`just sweep all` runs the cleanup on the same machines. Blank variables are
skipped and repeated SSH destinations are visited once. Both commands report
individual host failures and continue through the list.

### Install the local schedule

Run `just install-sweep` from a checkout that will remain in place. It registers
a daily 04:00 task in Windows Task Scheduler, a daily 04:00 Linux or WSL timer
with cron as the fallback, or a Sunday and Wednesday 04:00 launch agent on macOS.
On Linux and WSL, the systemd timer can run while you are logged out when
linger is enabled. If the installer says sweeps may stop after sign-out, an
administrator can enable background runs with `sudo loginctl enable-linger "$(id -un)"`.
Run `just uninstall-sweep` to remove the local schedule.

## Sweep script

**What:** The launch agent runs `scripts/macos-cargo-sweep.sh run` from the
checkout used to install it. Output goes to `~/Library/Logs/rusty-biscuit-sweep.log`.

**Frequency:** `com.ken.rusty-biscuit-sweep` launchd agent, **Sun + Wed 04:00**.
(launchd can't do "every 3 days at a fixed time"; twice weekly keeps the 04:00 window.)

**Root:** The checkout used to install the launch agent.

**Strategy — four escalating passes, most-targeted first:**

```bash
# When their combined size per target exceeds SWEEP_INCREMENTAL_MAX_GIB (default 15):
rm -rf <target>/*/incremental <target>/*/incremental.kache-auto
cargo sweep -r --installed      "$root"   # drop artifacts from uninstalled toolchains
cargo sweep -r --time 14        "$root"   # drop artifacts untouched >14 days
# Every sweep uses a size cap, oldest-first:
cargo sweep -r --maxsize 200GB  "$root"
# Below SWEEP_MIN_FREE_GIB (default 100 GiB), use 120GB instead:
cargo sweep -r --maxsize 120GB  "$root"
```

Plus a `[census]` line logging the 10 largest `target/` dirs before sweeping, and
`tmutil thinlocalsnapshots` afterwards so freed blocks actually return to the volume.

Passes 2–3 do the routine work (50–100+ GiB per run historically). Pass 4 caps
each target at 200 GB regardless of available disk space, tightening to 120 GB
below 100 GiB free. Cargo does not refresh artifact mtimes when it reuses them,
so size-based eviction can discard reusable dependencies and require restores or
recompilation. The larger unconditional cap limits that cost on roomy volumes
while preventing unbounded growth. Set `SWEEP_HARD_MAX_SIZE` to tune the
unconditional cap, `SWEEP_MAX_SIZE` for the pressure cap, and `SWEEP_MIN_FREE_GIB`
for the free-space floor. These are sweep-time limits; builds can exceed them
between sweeps.

The floor is a whole number of GiB, read as base 10. Leading zeros are allowed
and do not mean octal (`SWEEP_MIN_FREE_GIB=010` is 10 GiB), and an omitted or
empty value means 100. The range is 0 to 8796093022207 GiB, the largest floor
whose KiB value fits Bash's signed 64-bit arithmetic. Anything else (a sign, a
unit, a fraction, or a larger number) stops the script with exit code 2 before
any pass runs:

```text
$ SWEEP_MIN_FREE_GIB=50G scripts/sweep.sh
SWEEP_MIN_FREE_GIB must be an integer from 0 to 8796093022207, got: 50G
```

When free space cannot be read, the sweep keeps going and applies the tighter
120 GB pressure cap, logging
`[capacity] free space unavailable -- applying maxsize backstop`. That happens
when `df` fails (its output is then ignored even if it printed a number) and
when the free-space figure it reports is not plain digits within Bash's signed
64-bit range (for example `+5` or `1e12`).

**Pass 5 — out-of-tree orphans (added 2026-08-02).** Runs once for the host, not per root:

```bash
rm -rf <dir>   # cargo CACHEDIR.TAG + untouched > SWEEP_ORPHAN_DAYS (default: SWEEP_TIME_DAYS)
               # scanned under SWEEP_ORPHAN_DIRS (default: ${XDG_CACHE_HOME:-~/.cache})
```

Passes 1–4 can only reach target dirs *inside* a root, and only ones literally named `target`.
A build invoked with an explicit `--target-dir` elsewhere — what agent sessions and one-off
benchmark runs do routinely — lands outside every root under an arbitrary name, so no pass ever
sees it. On the WSL host three such directories (`~/.cache/rb-wsl-target`,
`~/.cache/rusty-biscuit-claudine-linux-target`, `~/.cache/rusty-biscuit-claudine-linux-native-target`)
reached **119 GiB** and took `/` to 92% full while `just sweep` reported success on every run.

Such a directory is an orphan by construction — no Cargo project points at it, so a stale one is
never reused and there is nothing worth sweeping incrementally; the whole directory goes. Candidates
are identified by the `CACHEDIR.TAG` Cargo writes into every target dir (matched on its
`created by cargo` line, so another tool's cache tag is not a candidate). Anything under a sweep root
or under `$CARGO_TARGET_DIR` is excluded and left to passes 1–4.

**Why incremental needs its own size-triggered pass (added 2026-08-01).** Cargo never
garbage-collects incremental state, and the `--time` pass structurally *cannot* reach it: every
build re-touches the incremental directory of each crate it compiles, so those artifacts are
perpetually fresh no matter how stale the work behind them is. On build-linux this grew to **53 GiB
— 40% of a 134 GiB target** — while a `--time 14` scan found *zero* files older than 14 days across
the whole tree. Size is the only trigger that works, and `cargo-sweep` does not cover this at all.
Removing the directory costs one non-incremental rebuild of the workspace crates; `deps/` is
untouched.

The size-triggered pass covers both Cargo's `incremental` directories and Kache's
managed `incremental.kache-auto` directories. All matching directories within each
`target` share one `SWEEP_INCREMENTAL_MAX_GIB` budget (default 15 GiB), across
profiles and cache types. When their combined size exceeds the limit, all those
incremental directories are removed. For example, 10 GiB in each cache type totals
20 GiB and triggers cleanup even though neither alone exceeds 15 GiB. Kache's adaptive
incremental compilation can create managed state even when ordinary Cargo
incremental directories are absent.

### Native Windows policy

`scripts/windows-cargo-sweep.ps1` provides the Windows scheduler integration.
It skips safely while Cargo, rustc, Clippy, or a linker is active, caps the
resolved target tree at 80 GB, and logs before/after capacity to
`%LOCALAPPDATA%\rusty-biscuit\logs\cargo-sweep.log`. Run
`just install-sweep` once to register the current-user task for every
day at 04:00. Inspect it with `just sweep-status`. The daily task is a
backstop: this target has grown by more than 50 GiB between two scheduled runs,
so schedule frequency alone cannot guarantee headroom.

The shared Cargo gate recipes also run `scripts/storage-preflight.sh`. It is a
no-op off Windows. Below 50 GiB free on Cargo's actual target volume, it first
runs the native 80 GB artifact cap and measures again; it refuses to start only
when that reclaim cannot restore the required headroom. With the current volume
layout, the cap restores roughly 83 GiB free and leaves about 33 GiB of
hysteresis before another reclaim. A higher floor would repeatedly discard and
rebuild artifacts without fixing the underlying capacity shortage.
`BISCUIT_BUILD_MIN_FREE_GIB` changes the threshold,
`BISCUIT_BUILD_SWEEP_MAX_GB` changes the automatic cap, and
`BISCUIT_BUILD_AUTO_SWEEP=0` disables automatic reclaim. Setting the minimum to
zero remains the explicit emergency override.

### WSL2 vhdx reclamation

Sweeping Cargo cannot fix every preflight failure. Where a WSL2 distribution
shares the target volume, its `ext4.vhdx` grows to the guest's high-water mark
and **never shrinks** — on build-win it reached 178.3 GiB holding 97 GiB of real
data, leaving 49.2 GiB free against the 50 GiB gate while the Cargo target tree
sat at 54.9 GiB, comfortably under every sweep cap. Sweep was correct to do
nothing; the space was not Cargo's.

WSL's own remedy, `wsl --manage <distro> --set-sparse true`, is refused upstream
as of WSL 2.7.11 ("Sparse VHD support is currently disabled due to potential
data corruption"). The `--allow-unsafe` override is not worth a dev distro, so
reclamation stays scheduled and manual.

`scripts/wsl-vhdx-compact.ps1` runs `fstrim` inside each WSL2 guest, measures
the resulting slack, and compacts only the distributions above
`-MinSlackGiB` (default 20) — a shutdown plus a multi-minute file rewrite is not
worth paying to recover a few GiB. It skips while Windows or in-guest build
processes are active, needs elevation for `diskpart compact vdisk`
(`Optimize-VHD` requires the Hyper-V module, which these hosts lack), and logs
to `%LOCALAPPDATA%\rusty-biscuit\logs\wsl-vhdx-compact.log`. Register the weekly
Saturday 03:00 task with `just install-wsl-compact`. From the repository
root in Windows PowerShell, inspect the task and per-distribution reclaimable
space with this command.

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/wsl-vhdx-compact.ps1 -Operation status
```

To reclaim space immediately, open an elevated Windows PowerShell session and
use `-Operation run`. Both scheduled and manual compaction run `wsl --shutdown`
when they have disks to compact, which ends running WSL sessions.

Every path is resolved at run time — distribution names and their `BasePath`
come from the `Lxss` registry, and the target volume from `cargo metadata` — so
no drive letter is committed anywhere. Two environment variables tune it:
`BISCUIT_WSL_MIN_SLACK_GIB` (compaction threshold) and
`BISCUIT_WSL_COMPACT_LOG` (log destination). The host's own `target-dir` lives
in an untracked `.cargo/config.toml`.

Both this script and the preflight probe set `MSYS_NO_PATHCONV=1` around
`reg.exe` and `wsl.exe`. Git Bash otherwise rewrites a bare `/s` switch, or the
guest's `/`, into a Windows path before the native tool sees the argument, which
fails in ways that read as a missing key or a missing mount point.

## Target size limits: **200GB**, or **120GB** under disk pressure

- `cargo-sweep`'s size unit is **decimal** and defaults to MB unsuffixed → 200GB = **186.3 GiB**, 120GB = **111.8 GiB**.
- Reference: a clean full workspace build+test (`just test`, 72 packages) = **71 G**, already with
  `debug = "line-tables-only"`. So ~41 GiB of headroom above a legitimate pre-release run.
- Sized from the sweep log, not a guess: single-target reclaims have hit 107 GiB, and live targets
  were observed at 222 G (`darkmatter`) and 135 G (`claudine`).
- **Do not size a cap from a partial build.** My first estimate of 20GB came from `sniff` (one
  package area only) and would have fought every full build.
- Every sweep applies a 200 GB cap (`SWEEP_HARD_MAX_SIZE`), regardless of free
  space. Below 100 GiB free (`SWEEP_MIN_FREE_GIB`), it uses the tighter 120 GB
  cap (`SWEEP_MAX_SIZE`); unreadable free space also selects the tighter cap.

**Revisit when:** representative build and edit cycles repeatedly exceed a cap
and cleanup causes costly rebuilds. Measure the useful working set before
changing either limit.

## Other settings, deliberately unchanged

- `[profile.dev] debug = "line-tables-only"` — already committed workspace-wide (`43056c8bc`).
  Nothing to do.
- `local_max_size` stays at 100GiB pending real post-purge usage data.
- `[profile.dev.package."*"] debug = 0` — enabled after dependency PDBs reached
  34 GiB on the constrained Windows host. Cargo excludes workspace members
  from this wildcard, so their backtraces retain line tables; dependency
  frames lose source locations. Independently measured on build-linux
  (2026-08-01, 93% full) at ~45 G reclaimable against its `deps/`: DWARF
  compresses 1.97x versus 2.79x for code, so debug info is 58% of logical
  bytes but 67% of on-disk bytes, and third-party crates are 82% of `deps/`
  (141.9 G of 173 G logical).
- `cargo-sweep` **stays** alongside kache. Not redundant: kache's per-crate keying degrades ~100×
  on a huge tree (~18 s/crate on a 957k-file `target/deps` vs ~30–170 ms clean).

The 280 GiB native-Windows build volume also carries a large WSL VHDX, so its
80 GB cap is intentionally lower than the 120 GB general default. A dry run
against a 141 GiB target measured 76.68 GiB reclaimable. That host's ignored
`.cargo/config.toml` also sets `build.incremental = false`; keep the setting
consistent because toggling it inside one target temporarily retains both
artifact variants.

This is a capacity guard, not a substitute for capacity. The long-term Windows
layout should place Cargo's target on its own ReFS Dev Drive rather than beside
the WSL VHDX. A separate volume isolates the two independently growing working
sets and gives kache the ReFS block-cloning semantics required to avoid a second
physical copy. Existing NTFS volumes cannot be converted in place; provision a
new volume, format it as a Dev Drive, and then update the host-only
`.cargo/config.toml` target directory. Keep kache disabled while the target and
store remain on NTFS.

### WSL VHD maintenance

Do not build this workspace in WSL on the constrained host. Before compacting
its VHDX, create and verify a backup on a different physical disk, stop WSL,
and confirm that the VHDX is detached. Reclaim guest blocks with the distro's
normal cleanup plus `fstrim`, then compact the detached disk from elevated
Windows. Do not enable WSL's sparse-VHD option as a substitute for compaction;
the option is explicitly unsafe and has open data-corruption reports.

## Why aggressive sweeping is now safe

Measured on identical commits, same workspace:

| | Cold store | Warm store |
| --- | --- | --- |
| Wall time | 35.1 min | **18.3 min** |
| Hit rate | 0% | **99.6%** (99.9% by compile cost) |

Swept artifacts come back as link-restores, not recompiles.

## Other hosts

- **build-linux** — kache is off. The 2026-10-06 store-to-checkout clone probe
  on ZFS failed with "operation not permitted", so this host does not qualify.
  A legacy `/usr/local/bin/cargo` shim nevertheless enabled kache 0.12.0 for
  cold builds (508 cache hits in the preceding 24 hours). It was backed up and
  replaced with the rustup Cargo proxy. Unix cross-check scripts now explicitly
  export empty `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER` values before
  compiling, overriding host configuration as well as automatic shims.
  One affected checkout held 492 read-only artifacts linked to cache blobs;
  those were replaced with independent writable copies. A follow-up repaired
  another 2,372 cache-linked artifacts in six clones. The final scan of 15
  target trees under `~/coding`, `~/ci-verification`, and `~/scratch` found zero
  remaining cache links; copied contents and unchanged cache blob metadata
  were verified. For any future recurrence, verify device/inode identity against the
  store before repairing links, and never chmod a shared inode. Passing a
  package feature only bypasses the release build and changes test coverage;
  it does not repair cache drift. The host's
  `~/.cargo/config.toml` also records that activation disables incremental compilation at ~670 ms
  per edit-rebuild. Sweep is scheduled here by **cron, daily 04:00** (`crontab -l`), logging to
  `~/.local/state/rusty-biscuit-sweep.log`, and it sweeps `~/coding/rusty-biscuit`, not
  the standing `cross-check` clones. Two host constraints to know:
  - `~/.config` is a **read-only CIFS mount** (`//192.168.100.97/config`, `uid=0,gid=0`), so
    `just install-kache` reports (no longer fails on) its config-seeding step — and on this host
    init's config write cannot land either, which is one more reason the probe keeps it off — and
    `~/.config/systemd/user` is unavailable — hence cron rather than a systemd user timer. The
    kache store therefore sits at kache's own 50 GiB default cap.
  - The volume reported **200 G**, with 101 G available on 2026-10-06; the
    retained kache store was 44.9 GiB. A 120GB target backstop must account for
    that store and the rest of the system, not just target bytes.
- **build-win** (ext4 in WSL2) — kache deferred. Hardlink mode means the store is a real second copy,
  and there's one worktree so nothing to dedup against. If adopted: `local_max_size` ~30GiB against
  its 196 G filesystem, or give it a btrfs/XFS-reflink second VHDX (the ext4 probe does not
  qualify, so init leaves kache off there).
  Sweep is scheduled **inside the WSL guest** by a systemd user timer, **daily 04:00** with
  `Persistent=true`, logging to `~/.local/state/rusty-biscuit-sweep.log`. Three things to know:
  - The Windows Task Scheduler policy on the same machine does **not** cover this. It sweeps `C:\`
    and cannot see the guest's ext4 filesystem, which is where `target/` actually lives. Until
    2026-08-02 the guest had no schedule at all and reached 92% full.
  - `Persistent=true` is the point of choosing a timer over cron here: a dev box is routinely
    powered off at 04:00, and cron silently skips those days rather than catching up at next boot.
  - `systemctl --user enable` **fails** on this host — it writes its `.wants` symlink under
    `~/.config`, a CIFS mount with no symlink support. The units therefore live in
    `~/.local/share/systemd/user` (local disk) and `linux-cargo-sweep.sh` links them into
    `timers.target.wants/` there by hand, which systemd honours identically.
- Install the latest release (floor **0.23.0**) by hand where wanted, not a package-repo
  default (`just install-kache`). Verify with the two-directory test:
  build a small crate in dir A, copy to B, `rm B/target`, rebuild — B should hit every entry and
  the store should not grow.

## Files and backups

```
scripts/sweep.sh                                              (version-controlled; `just sweep`)
scripts/linux-cargo-sweep.sh                        (version-controlled; `just install-sweep`)
scripts/macos-cargo-sweep.sh                        (version-controlled; `just install-sweep`)
scripts/windows-cargo-sweep.ps1                   (version-controlled; `just install-sweep`)
scripts/wsl-vhdx-compact.ps1                        (version-controlled; `just install-wsl-compact`)
~/.local/bin/rusty-biscuit-sweep.sh                      (+ .bak)   [Mac]
~/Library/LaunchAgents/com.ken.rusty-biscuit-sweep.plist  (+ .bak)  [Mac]
~/.config/kache/config.toml                                         [Mac; unwritable on build-linux]
crontab -l                                                          [build-linux schedule]
~/.local/share/systemd/user/rusty-biscuit-sweep.{service,timer}     [build-win WSL schedule]
~/.local/state/rusty-biscuit-sweep.log                              [Linux log, both hosts]
```

The Mac launchd wrapper and plist predate `scripts/sweep.sh` and remain unversioned — only the
`.bak` copies beside them. The sweep logic itself now lives in the repo; the host-specific pieces
are only the scheduler entry and the roots list.
