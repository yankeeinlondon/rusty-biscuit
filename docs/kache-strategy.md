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
- **Sweep:** version-controlled at `scripts/sweep.sh` (four per-target passes over every
  live worktree + a stale-external-target pass + census below), run via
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

Cargo never deletes old build output, so every `target/` directory grows until
something prunes it. The sweep is that pruning. Run these commands from any
checkout or worktree of this repository:

| Command | What it does |
| --- | --- |
| `just sweep-status` | Previews this machine without changing anything: the checkouts and targets in scope, what each pass is expected to free, free space now and after, and the state of the installed schedule |
| `just sweep` | Applies the cleanup policy on this machine |
| `just install-sweep` | Registers the scheduled sweep for this machine |
| `just uninstall-sweep` | Removes the scheduled sweep from this machine |

`just sweep` and `just sweep-status` also accept an SSH destination or `all`;
see [Sweep another machine](#sweep-another-machine).

On Linux, WSL2, and macOS the sweep needs Python 3.9 or later and
`cargo-sweep`. `just sweep` installs `cargo-sweep` when it is missing; the
scheduled job and `scripts/sweep.sh` do not, so run `just sweep` or
`just _ensure-cargo-sweep` once on a new machine. Native Windows uses Windows
PowerShell 5.1 and expects `cargo-sweep.exe` in `%USERPROFILE%\.cargo\bin`. The
interactive preview shows scan progress and terminal styling. Redirected output
stays plain, and `NO_COLOR=1` disables terminal colors.

### Which checkouts a sweep covers

By default a sweep covers every live worktree that Git has registered for the
repository you run it from: the primary checkout first, then the linked
worktrees in the order `git worktree list` prints them. Running it from a
linked worktree therefore covers the primary checkout and every sibling too.
The preview lists the selection first:

```text
Checkouts:
  ~/coding/rusty-biscuit (primary)
  ~/wt/rusty-biscuit/feat-a (linked)
  ~/wt/rusty-biscuit/fix-b (linked, detached)
```

- Detached and locked worktrees are included and labeled as such.
- Bare, missing, and prunable registrations are skipped and listed as
  `Skipped` with the reason. A registration Git calls prunable is skipped only
  when its `.git` entry is confirmed absent. If that entry cannot be read, the
  sweep stops with an error instead of silently dropping a live checkout.
- A registered path that now belongs to another repository, or that repeats
  an earlier worktree through another spelling (a symlink, for example), is
  skipped.
- An independent clone is never in scope, even when it sits under
  `CODING_DIR` or inside a worktree. That covers a second standalone clone of
  this repository, the cross-check clones, and checkouts such as
  `~/.cache/rb-p7/repo`. They are not registered worktrees, and the project
  search inside a checkout does not descend into a nested Git checkout. Clean
  or retire those yourself (`cross-check-refresh` retires cross-check clones).
- If Git cannot list the worktrees, or the directory you run from is not
  inside a Git repository, the sweep stops before it cleans anything and says
  why.

To sweep only particular directories, name them. This explicit scope cleans
the directories you list and nothing else:

```bash
bash scripts/sweep.sh --dry-run ~/wt/rusty-biscuit/feat-a          # preview one worktree
bash scripts/sweep.sh ~/wt/rusty-biscuit/feat-a ~/scratch/bench-ws  # clean two directories
```

The other registered worktrees of each repository you name stay protected:
none of their targets is treated as stale. A directory outside Git is
accepted, and Cargo runs from it. A directory that does not exist or is not a
directory stops the run before any cleanup, so a typo cannot turn into a
partial sweep. Run the explicit form with `cargo` and `cargo-sweep` on your
`PATH`.

On native Windows, `-RepoRoot` selects one checkout and `-MaxSizeGB` changes the
80 GB cap. Add `-DryRun` to preview:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/windows-cargo-sweep.ps1 -RepoRoot C:\coding\rusty-biscuit -MaxSizeGB 60 -DryRun
```

The Windows build preflight uses this form and passes only its own checkout;
see [Native Windows policy](#native-windows-policy).

### Which target directories it cleans

A sweep asks Cargo where each selected checkout's build output actually goes,
so a `target-dir` set in `.cargo/config.toml` or in `CARGO_TARGET_DIR` is
honored, including one outside the checkout. Nested Cargo projects inside a
checkout are found as well. Each physical target directory is processed once,
however many checkouts build into it, and the preview names every user:

```text
Targets:
  ~/wt/rusty-biscuit/feat-a/target  ~211.8 GiB
    used by ~/wt/rusty-biscuit/feat-a
  ~/.cache/shared-target  ~40.1 GiB
    used by ~/coding/rusty-biscuit, ~/wt/rusty-biscuit/fix-b
```

A configured target is listed as `Skipped`, with the reason, and left alone
when it lies inside a checkout that is not selected (for example another
worktree's `target/` when you named explicit roots), when it is itself a Git
checkout, when it contains one of this repository's worktrees or a root you
named, or when it contains any other Git checkout that a cleanup pass could
harm (described below). The `Skipped` line names the checkout it found:

```text
  Skipped ~/wt/rusty-biscuit/feat-a/target: contains the Git checkout at ~/wt/rusty-biscuit/feat-a/target/clone, which holds Cargo build output (used by ~/wt/rusty-biscuit/feat-a)
```

The passes do not stop at the profile directories you know (`target/debug`,
`target/release`). `cargo-sweep` treats any directory that holds a
`.fingerprint` directory as a build profile, and deletes whole the
`<name>-<16 hex digits>` entries Cargo creates for each build unit: those in
the profile's `build`, `deps`, `native` and `.fingerprint` directories, and
any directly in the profile. On Linux and macOS the incremental-cache pass
also deletes any `incremental` or `incremental.kache-auto` directory,
wherever it lies inside the target. Everything inside such an entry goes with
it. For example, a build script's output directory,
`target/debug/build/<crate>-<hash>/out`, is deleted with its build unit.

Cleanup may only delete what Cargo owns and recreates on the next build. A
separate project cloned somewhere under `target/` is not that: its source
edits and its own build cache would be lost. So the sweep searches the whole
target, those profile subdirectories included, for directories holding a
`.git` entry. It does not follow links, does not look inside a checkout it
found, and checks each one:

| Where the checkout is, and what it holds | What the sweep does |
| --- | --- |
| inside something a pass deletes whole (see above), or anywhere in a profile's `build`, `deps`, `native` or `.fingerprint` whatever its name, and whatever it holds, even if it was built with its output elsewhere | skips the whole target and lists it as `Skipped` |
| elsewhere, holding a `.fingerprint`, `incremental`, or (Linux and macOS) `incremental.kache-auto` directory anywhere inside it | skips the whole target and lists it as `Skipped` |
| elsewhere, sources only, for example `target/clone` or a test's fixture repository at `target/debug/.ci-build-wrappers/…/workspace` | sweeps the target as usual; no pass reaches the checkout |
| a directory the sweep cannot read | lists the target under `Not assessed` and leaves it alone, because a checkout there cannot be ruled out |

If the skipped path includes `debug/deps/wt-mixed-fixture-templates` or
`debug/deps/wt-remove-fixture-templates`, older `wt` tests cached Git fixtures
beside the test executable. Stop those tests and move both template directories
out of `deps` in each affected target. For example, move them into a new
`debug/old-wt-fixtures/` directory to preserve any newer templates already in
`debug/`. Run `just sweep-status` again to check for other skipped paths.
Current tests store their templates directly under the profile directory.

For example, with a clone in a build script's output directory:

```text
  Skipped ~/wt/rusty-biscuit/feat-a/target: contains the Git checkout at ~/wt/rusty-biscuit/feat-a/target/debug/build/x-1a2b3c4d5e6f7a8b/out/clone, which a cleanup pass could delete (used by ~/wt/rusty-biscuit/feat-a)
```

Native Windows runs only the size pass, so there only `cargo-sweep`'s
deletions count; a checkout in an `incremental` directory is skipped there
only when it holds build output of its own.

If any other part of the target cannot be read, the target is also listed
under `Not assessed` and left alone. To bring a skipped target back into the
sweep, delete or move the checkout it names.

External targets that are in use are also
protected from the [stale-target pass](#sweep-script), which only removes
directories that nothing in scope uses.

#### Cargo's newer target layout is not cleaned

`cargo-sweep` 0.8 finds build output by looking for a `.fingerprint` directory
in each profile (`target/debug/.fingerprint`). Cargo 1.100 no longer creates
one: it keeps each unit's output and fingerprint together under
`target/debug/build/<package>/<hash>/`. In a target built that way,
`cargo-sweep` reports `nothing` to clean, so the age, toolchain, and size
passes free no space and still succeed. Only the incremental-cache pass works.

This repository's own builds are unaffected while `rust-toolchain.toml` pins a
version with the older layout (1.98.1 has it). Before advancing the pin, check
that the installed `cargo-sweep` supports the new layout. The tests in
`scripts/test-sweep.py` that run the real `cargo-sweep` build with the pinned
toolchain, so they fail if it does not.

### Read the preview

`just sweep-status` estimates and never removes anything. Every figure that
starts with `~` is an estimate. This is a trimmed preview from a Linux host
with three worktrees on one volume:

```text
Sweep preview: build-linux

Checkouts:
  ~/coding/rusty-biscuit (primary)
  ~/wt/rusty-biscuit/feat-a (linked)
  ~/wt/rusty-biscuit/fix-b (linked)

Targets:
  ~/coding/rusty-biscuit/target  ~0.0 B
    used by ~/coding/rusty-biscuit
  ~/wt/rusty-biscuit/feat-a/target  ~211.8 GiB
    used by ~/wt/rusty-biscuit/feat-a
  ~/wt/rusty-biscuit/fix-b/target  ~42.7 GiB
    used by ~/wt/rusty-biscuit/fix-b

Disk space:
  Volume                      Total         Used     Free now     Free after
  /                       450.0 GiB    416.8 GiB     33.2 GiB     ~287.6 GiB

Expected to reclaim:
  Incremental caches                     ~215.2 GiB
  Artifacts older than 14 days            ~81.0 KiB
  Cargo size cap (200 GB) (estimated share)    ~39.2 GiB
  Estimated reclaim                      ~254.4 GiB

No savings expected:
  Artifacts from removed toolchains
  Cargo size cap (120 GB)
  Stale external targets

Schedule: Systemd timer loaded | Next Wed 2026-12-02 04:26:00 UTC | Last result: complete (2026-12-01T04:12:09+00:00)
    Runner     ~/coding/rusty-biscuit/scripts/linux-cargo-sweep.sh
    Directory  ~/coding/rusty-biscuit
    Settings   same as the manual preview
Shared blocks and snapshots can reduce actual savings.
```

- **Disk space** has one row per volume that a selected checkout, target, or
  stale candidate touches, labeled by its mount point. On macOS, APFS volumes
  that share one container's free space share one row, labeled with the
  container. `Free after` is free space now plus the estimated reclaim on that
  volume, so several worktrees on one disk add up to one projection.
- **Expected to reclaim** lists the passes that should free space. A size cap
  is marked `(estimated share)` when earlier passes already remove part of the
  overage; the preview then credits only the remaining part. Those earlier
  passes include another target's, when one target directory lies inside
  another, for example two worktrees configured with `~/.cache/cargo` and
  `~/.cache/cargo/feat-a`. Cargo sizes each cap against the unchanged
  directory, so both dry runs can name the same files. The preview counts each
  file once, and subtracts from the inner target's overage whatever the outer
  cap already removes inside it (and the other way round when the inner target
  comes first). If the outer cap removes 16 KiB inside the inner target and
  the inner target is 12 KiB over its cap, the inner target expects nothing
  more, as the real run finds.
- **No savings expected** lists passes that run but should free nothing. Here
  the primary checkout's empty target got the 120 GB cap: its cap was chosen
  from the volume's projected free space before the later worktrees' reclaim
  was counted (see [cap selection](#sweep-script)).
- **Stale external targets** lists directories the stale-target pass would
  remove, and those it keeps with the reason (`Kept <path>: <reason>`).
- **Not assessed** and `Estimate incomplete` name anything that could not be
  read. The command then exits nonzero, and the affected volume's `Free after`
  reads `Incomplete`. A volume is affected when the unassessed part is on it
  (a target counts as being on the volume where the sweep found it, even if
  it has since moved); on macOS, an APFS volume whose capacity cannot be read
  also affects the other volumes in its container. When the volume cannot be
  known, for example a project directory the sweep could not search, every
  volume is affected. A later target on an affected volume is previewed with
  the 120 GB pressure cap, because its projected free space is unknown.
- A worktree that is removed, replaced, or made unreadable after the sweep
  found it (for example, its `.git` entry is deleted while the preview runs)
  is named in the same way, beside its entry under **Checkouts** and as
  `(missing)`, `(changed)`, or `(unreadable)` in each target's `used by`
  list. Every selected worktree is checked, including one whose target does
  not exist yet. A target it shares with a worktree that is still there is
  estimated as usual, but the estimate is incomplete:

  ```text
  Checkouts:
    ~/coding/rusty-biscuit (primary)
    ~/wt/rusty-biscuit/feat-a (linked): the selected checkout no longer exists

  Targets:
    ~/.cache/shared-target  ~40.1 GiB
      used by ~/coding/rusty-biscuit, ~/wt/rusty-biscuit/feat-a (missing)
  ...
  Estimate incomplete for ~/wt/rusty-biscuit/feat-a (the selected checkout no longer exists).
  ```

On Linux, WSL2, and macOS the estimate uses allocated disk blocks and counts
each file once across all passes and targets; a file with several hard links
counts only when its last link would be removed. Native Windows estimates from
the artifact sizes Cargo reports. For a target that lies inside another
selected target, or holds one, it sizes the files Cargo lists instead
(`cargo-sweep --verbose`), so a file both dry runs list counts once, and a
row marked `(estimated share)` credits only the part of its overage that the
other target's cap does not already remove. When the other target's cap
would remove a directory that holds the whole nested target, the two
estimates cannot be told apart, and the preview reports
`Estimate incomplete for <target> (… which holds this target)`. On every platform, blocks shared with
another file (reflinks, ReFS block clones, a kache store) and snapshots can
make the real gain smaller than the estimate.

The **Schedule** line reports the registered job as the scheduler sees it,
which can differ from what the manual preview uses:

| Detail | Meaning |
| --- | --- |
| `Systemd timer`, `Cron entry`, or `Launch agent`, then `loaded` or `installed but not loaded` | Which scheduler holds the job. Two headlines mean two registrations, for example a leftover cron line beside a timer; reinstall to leave one |
| `Next …`, `Last result: …` | The next run and the outcome of the last one (`none recorded` before the first). See the outcomes below |
| `Last logged: …` | The newest outcome in the log when it cannot be shown to come from the scheduler's last run: an earlier run, kept as history beside `Last result` |
| `History unavailable: could not read <path>: <reason>`, `History unavailable: could not read the user journal: <reason>` | The log (or, for a systemd timer, the user journal) exists but could not be read, for example `Permission denied`. History is optional: `Last result` still shows the scheduler's own result, the warning color still follows it, and the preview exits as it would without the problem. A cron entry keeps no result of its own, so it then shows `none recorded`. Fix the file's permissions to see the logged outcome again |
| `Cannot start: runner missing: <path>`, `working directory missing: <path>`, `interpreter missing: <path>`, `no command is registered` | The job is registered but cannot start; see [Repair a schedule that cannot start](#repair-a-schedule-that-cannot-start) |
| `Cannot start: the registered command could not be read`, with the reason on the next line, for example `could not read the loaded command: ExecStart.data[1]: not an (sasb...) entry` | The job is registered, but the scheduler described its command in a shape status cannot trust, so what it starts is unknown and `Runner` reads `unknown`. The reason names the field and entry, here the second `ExecStart` command systemd reported: every command is checked, not only the first. Reinstall to replace it |
| `Runner`, `Directory` | The script and working directory the job runs |
| `Log` | The log the job itself writes and that `Last result` and `Last logged` are read from: the registered `SWEEP_LOG`, else the runner's default as the scheduler would start it (see the log paragraph below). A `SWEEP_LOG` set only in the shell running status describes a manual run and never changes it. On Linux and WSL2, `bash scripts/linux-cargo-sweep.sh status` ends with the last five lines of each such log under `--- last run: <registration> log <path> ---`; a log that is absent or cannot be read has no tail |
| `History unavailable: the log path is unknown: …`, `History unavailable: the loaded job has no stdout path, …` | Where the job logs cannot be told: its own environment could not be read, or it leaves the log to the scheduler's environment (systemd's user manager) and that could not be read, or (macOS) the loaded job has no output file, so launchd discards its output, or the registered log path is relative and the directory the job runs in is not registered. `Last result` shows the scheduler's own result alone |
| `Then runs <command>` (native Windows: `Then runs:`) | The job runs more than one command in turn, for example a systemd drop-in added an `ExecStart` or a Windows task holds a second action. `Runner` and `Directory` describe the first command, which starts the job; each later one is listed in order. Install and rollback compare the whole list, so reinstall to leave the sweep command alone |
| `Roots … (registered explicitly; …)` | An older registration that froze a root list instead of discovering worktrees |
| `Settings SWEEP_MAX_SIZE=100GB (manual 120GB)` | A registered `SWEEP_*` setting that differs from the manual invocation. Only differences are shown; `same as the manual preview` means none |
| `Settings … inherited from the scheduler: unknown` | Settings the registration does not set, so the scheduler's own environment decides them |
| `Also sets …` | Other registered `SWEEP_*`, `CARGO*`, or `RUST*` variables, such as `SWEEP_LOG` |
| `a second copy of the job is loaded in user/501: runner <path>, directory <path>; reinstall to keep one` | macOS only: launchd holds the job in both the `gui/<uid>` and `user/<uid>` domains, each with its own runner and directory. Reinstalling retires both and loads one; the hint is left off when a copy cannot be reloaded (next row) |
| `the job loaded in user/501 cannot be reloaded from its property list: …; reinstalling is refused until …` | macOS only: the plist launchd loaded that job from is gone, unreported, or now holds a different command, directory, or `SWEEP_*` setting (for example a cap edited without reloading), so a failed reinstall could not put the job back. Run `just uninstall-sweep`, then `just install-sweep` |
| `Cron entry unknown: …`, `Systemd timer unknown: …`, `Launch agent unknown: …` | The scheduler itself could not be read, so whether it holds a job is unknown. For example `crontab -l` was refused, `the systemd user manager is running but does not answer: …`, or `launchctl print` was denied. A job may still be loaded there even when its files are gone. A readable scheduler is still listed beside it. Until it can be read, install changes nothing, and uninstall leaves that scheduler unchanged, removes the other one it can read, and exits nonzero |
| `Not installed` | No job is registered; run `just install-sweep` |

`Last result` says what the last scheduled run did, not only whether its
process exited cleanly. A run that found a build in progress exits 0 so the
scheduler does not count it as a failure, yet it cleaned nothing. Only the
run's own log tells these apart: on Linux and WSL2 the runner's log
(the `SWEEP_LOG` registered with the job, else
`rusty-biscuit-sweep.log` in the state directory the scheduler gives the job,
usually `~/.local/state`; see the log paragraph below), on macOS the launch agent's
configured output log. Status reads the log of the registered job, so
running it with a different `SWEEP_LOG` (for example, after directing a
manual sweep elsewhere) does not change what it reports. The runner writes each run into that
log between a start line and an exit line, with the outcome in between:

```text
=== 2026-12-02T04:00:01+00:00 ===
Sweeping 1 checkout(s):
...
Sweep deferred because build processes are active.
=== exit 0 ===
```

The status takes the scheduler's own record of its last run, then attaches
the log's outcome only when it can show that the newest finished run in the
log *is* that run:

| Scheduler | The logged run is the scheduler's last run when |
| --- | --- |
| systemd timer | it started while that run's process was running. systemd records when the process started and exited; when it no longer has them, the user journal's start and finish entries for the job are used |
| launch agent | it ended with the exit status launchd reports, and no later run has started in the log since. launchd records no run time, but the runner writes its start line before anything can fail, so even a run that stops before it finds the worktrees leaves its own entry |
| cron entry | always: cron keeps no result of its own, so the newest finished run in the log is the only record |

```mermaid
flowchart LR
    S[Scheduler's last run] --> Q{Newest finished run<br/>in the log is that run?}
    L[Log] --> Q
    Q -- yes --> A["Last result: the logged outcome (start time)"]
    Q -- no --> B["Last result: the scheduler's result<br/>Last logged: the logged outcome"]
```

When the log cannot be tied to the last run, the scheduler's result stays the
`Last result`, and the log's newest outcome is shown on its own line as
`Last logged`, the record of an earlier run. An older outcome never replaces
the scheduler's latest result. Here systemd's last run exited cleanly but
left nothing in the log (for example, the log was moved), and the deferral is
from the run before it:

```text
Schedule: Systemd timer loaded | Next Thu 2026-12-03 04:26:00 UTC | Last result: success
    Last logged: deferred: build processes were active (2026-12-01T04:12:09+00:00)
    Runner     ~/coding/rusty-biscuit/scripts/linux-cargo-sweep.sh
```

A launch agent log written before the runner added start and exit lines is
only ever shown as `Last logged`, without a start time.

| `Last result` | Meaning |
| --- | --- |
| `complete (2026-12-02T04:00:01+00:00)` | Cleanup ran to the end; the time is when the run started |
| `deferred: build processes were active (…)` | A build was running, so nothing was cleaned; the next run tries again |
| `incomplete: parts were left unassessed (…)`, `incomplete: deferred, and parts were left unassessed (…)` | Some checkouts or targets could not be assessed; the log lists them |
| `failed during Incremental caches (…)` | A cleanup pass failed; the log names the target and error |
| `failed with exit status 1 (…)` | The run failed without an outcome line, for example because it could not find the worktrees; the log holds its error |
| `failed with exit status 203/EXEC`, `exit-code (exit status 203)`, `timeout (exit status 0)`, `signal (exit status 9)` | The scheduler's own result. A runner that could not start, was stopped by a signal, or ran out of time leaves no finished run in the log, so any logged outcome is an earlier run's `Last logged` |
| `success` | The scheduler reports a clean exit, but no logged run can be shown to be that one (for example, the log was removed or moved) |

Every result other than `complete` and `success` shows the schedule line in
the warning color.

On native Windows the schedule is one line of fields separated by `|`: the
task state (for example `Ready`), `Next …`, any blocker that keeps the task
from starting (`Launcher missing: <path>` when the program the task starts,
usually `powershell.exe` by full path, is gone; `Launcher unknown: …` when the
action names no program; `Runner missing: <path>`; `Directory missing: <path>`;
`Action unknown: …` when Task Scheduler's list of actions cannot be trusted,
naming `Actions` and the entry, such as `Actions is null`,
`Actions[1] is not a program action`, or
`Actions[0].Arguments repeats -MaxSizeGB`. Every action is checked, not only
the first, and the task still shows as registered; `No action is registered`
is kept for a task whose action list is empty),
`Legacy root <path>` for an older task that
froze `-RepoRoot`, `Cap N GB (manual M GB)` when the registered cap differs
from the manual one, `Last result` as Task Scheduler reports it (`success`,
`running`, or a hexadecimal code) with the time that run started, and
`Last logged` with the newest outcome line in the log and its time. Both are
shown because a manual `just sweep` writes the same log, so no log line can be
shown to be the task's run; compare the two times. A `Last result` other than
`success` shows the line in the warning color:

```text
Schedule: Ready | Next 12/03/2026 04:00:00 | Last result success 2026-12-02T04:00:00+00:00 | Last logged deferred 2026-12-01T04:00:02.0000000+00:00
```

A log that exists but cannot be read, for example while another process holds
it open exclusively or when a directory stands at its path, replaces
`Last logged` with
`History unavailable: could not read <path>: <reason>`. The rest of the line,
`Last result` included, is unchanged, and the preview exits as it would
without the problem. `windows-cargo-sweep.ps1 -Operation status` prints the
same line in place of the log's last lines and still succeeds. A task whose
`-LogPath` is relative is read in the task's working directory; one with no
working directory shows
`History unavailable: the log path is unknown: logs\sweep.log is relative and the task has no working directory`
in the same place and reads no log.

A task that cannot be read shows
`Unknown | Registration unreadable: <message>` rather than `Not installed`,
and install and uninstall stop with that message without changing the task.

### Run a sweep

`just sweep` applies the same passes the preview estimated, in the same order:
the selected checkouts in turn, then one stale-target pass for the machine. A
real run prints each pass as it goes and finishes with the free-space change
it observed on each volume it touched:

```text
Sweeping 1 checkout(s):
  /tmp/sweep-proof/ws (explicit)
[census]      0.0 GiB  /tmp/sweep-proof/ws/target
[Artifacts older than 14 days] /tmp/sweep-proof/ws/target
[Artifacts from removed toolchains] /tmp/sweep-proof/ws/target
[capacity] 172.8 GiB free >= 100.0 GiB floor at /tmp/sweep-proof/ws/target -- applying unconditional cap
[Cargo size cap (200 GB)] /tmp/sweep-proof/ws/target
[volume] /tmp: 172.8 GiB free before, 172.8 GiB after (observed change +120.0 KiB)
Passes applied:
  Artifacts older than 14 days: /tmp/sweep-proof/ws/target (checkout /tmp/sweep-proof/ws)
  ...
Sweep complete.
```

The `[volume]` line is measured, not estimated. It includes anything else
that wrote to or freed space on that volume while the sweep ran, and it
excludes freed blocks that a snapshot still holds, so it can differ from the
preview in either direction. On native Windows the log carries the same
measurement as `volume <root> free_gib=… freed_gib=…`.

A sweep checks for running build processes before each destructive step:
`cargo`, `rustc`, `clippy-driver`, and `cargo-nextest` on Linux, WSL2, and
macOS; `cargo`, `rustc`, `clippy-driver`, `link`, and `lld-link` on native
Windows. What happens next depends on who started the sweep.

**`just sweep` waits.** It names the running build, waits for it to finish, and
then sweeps. This applies to another machine (`just sweep build-win`) too:

```text
Waiting for build processes to finish: cargo, rustc (12) in ~/wt/rusty-biscuit/feat-a. Press Ctrl-C to cancel.
Still waiting after 1 min: cargo, rustc (3) in ~/wt/rusty-biscuit/feat-a.
Build processes finished; sweeping now.
```

It reports again every minute while it waits. Press Ctrl-C to give up; nothing
is cleaned while a build runs. If a build starts partway through, the sweep
finishes the pass it is on, reports what it applied, and waits again. After
every wait it looks up the checkouts and targets afresh, because the build may
have changed which ones are safe to clean. A process that never exits, such as
a server left running under `cargo run`, keeps the sweep waiting; the message
says what to stop.

**A scheduled sweep defers.** Nobody is there to wait, and the next run tries
again. `scripts/sweep.sh` and the Windows build preflight do the same. The
sweep stops cleanly and exits 0, or 1 when
part of the scope was left unassessed, including a worktree that disappeared
before the sweep stopped. On Linux,
WSL2, and macOS it prints `Sweep deferred because build processes are active.`
followed by what it already applied, or `No passes were applied.`, then any
parts left unassessed. Native Windows logs
`Sweep deferred because build processes are active: rustc. Completed passes: none`
(or the passes it completed), followed by `sweep incomplete: …` when a part
was left unassessed. A scheduled run records its deferral in the log like any
other outcome, so `just sweep-status` shows it as the last logged result. If a
directory changes while it is being removed, the sweep retries once when no
build is active. A failed pass stops all further cleanup on that machine and
exits 1, as does a run that left any part unassessed.

A run checks every selected worktree before its first pass, each target's
users before each pass on that target, and every selected worktree again
before it reports any outcome: a completed run, a build deferral, a failed
pass, or a failed cargo-sweep install. A worktree that is gone or replaced is
named (`[checkout] <path>: the selected checkout no longer exists`; on native
Windows, `checkout lost <path>: …`) and the run ends incomplete with exit 1.
A target whose first listed user is that worktree is left in place, because
the passes run Cargo from it; a target whose first listed user is still there
is cleaned as usual.

The outcome itself is still reported, so a deferral or failure keeps its own
line and the passes it already applied. For example, a worktree removed while
an earlier target was being cleaned, followed by a build starting, logs on
native Windows:

```text
  checkout lost C:\src\repo-feature: the selected checkout no longer exists
[…] Sweep deferred because build processes are active: rustc. Completed passes: Cargo size cap (80 GB) on C:\src\repo\target
[…] sweep incomplete: C:\src\repo-feature: the selected checkout no longer exists
```

A failed pass on native Windows appends the same list to its outcome line
(`sweep failed: …. Completed passes: …. Left unassessed: …`); Linux, WSL2,
and macOS list it under `These parts were left unassessed:`.

### Sweep another machine

Pass an SSH destination to preview or clean another machine, or `all` to
visit several:

```bash
just sweep-status build-win
just sweep build-macos
just sweep-status all
```

The destination needs noninteractive SSH access. It runs the **calling
checkout's** sweep scripts, not its own: they are sent over SSH as a bundle,
staged in a temporary directory, and removed afterwards, so a destination
whose checkout is older still runs the current policy. The destination's
checkout only decides which repository's worktrees are in scope, and the
preview's schedule line describes the destination's own registration.

The destination picks that checkout in this order:

| Destination | 1st | 2nd | 3rd |
| --- | --- | --- | --- |
| Linux, WSL2, macOS | `$CODING_DIR/rusty-biscuit` (`~/coding` when `CODING_DIR` is unset in the destination's login shell) | `$CODING_DIR/<host>--<worktree>/rusty-biscuit`, the cross-check clone for the calling worktree | — |
| Native Windows | `%CODING_DIR%\rusty-biscuit` (`%USERPROFILE%\coding` when unset) | the working directory of the installed `RustyBiscuit-CargoSweep` task | the cross-check clone for the calling worktree |

When none exists, the command fails with `No sweep checkout found on <host>`.
A native Windows destination is recognized whether its SSH shell is PowerShell
or `cmd.exe`. The fixed loader `scripts/windows-sweep-remote.ps1` travels as
`-EncodedCommand` and the bundle on standard input, which needs `python3` on
the calling machine. A WSL destination sweeps inside the Linux guest with the
Linux policy. `just sweep HOST` also installs `cargo-sweep` on a Unix
destination when it is missing. Schedules are local only: `just install-sweep`
and `just uninstall-sweep` take no host.

`all` visits this machine, then the SSH destinations in `BUILD_WIN`,
`BUILD_WSL`, `BUILD_MACOS`, and `BUILD_LINUX`, in that order. Blank variables
are skipped, a destination repeated across variables is visited once, and a
variable set to `all` is reported as an error. Each host's failure is reported
and the list continues; the command exits nonzero if any host failed.

### Install the local schedule

Run `just install-sweep` on the machine you want swept, from any of its
worktrees. It registers one job with the platform's scheduler:

| Platform | Scheduler | When it runs | Log |
| --- | --- | --- | --- |
| Linux, WSL2 | systemd user timer `rusty-biscuit-sweep.timer`, units in `~/.local/share/systemd/user` | daily 04:00, up to 30 minutes late (randomized); a run missed while the machine was off happens at next boot | `~/.local/state/rusty-biscuit-sweep.log` |
| Linux, WSL2 without a usable systemd user manager | a cron line under the `# rusty-biscuit-sweep (managed by scripts/linux-cargo-sweep.sh)` marker | daily 04:00; a missed run is skipped | `~/.local/state/rusty-biscuit-sweep.log` |
| macOS | launch agent `com.ken.rusty-biscuit-sweep`, `~/Library/LaunchAgents/com.ken.rusty-biscuit-sweep.plist` | Sunday and Wednesday 04:00 (launchd cannot express "every 3 days at a fixed time"; twice weekly keeps the 04:00 window) | `~/Library/Logs/rusty-biscuit-sweep.log` |
| Native Windows | Task Scheduler task `RustyBiscuit-CargoSweep` | daily 04:00; runs when next possible after a missed start, whether or not you are signed in | `%LOCALAPPDATA%\rusty-biscuit\logs\cargo-sweep.log` |

On Linux and macOS, setting `SWEEP_LOG` when you install moves the log: the
installer registers it with the job, and a log the job names itself always
wins. Otherwise a Linux job writes `rusty-biscuit-sweep.log` in its
`XDG_STATE_HOME`, else in `$HOME/.local/state`, using the values the job
starts with. Status works out that path the same way; the shell you run it
from never changes it. Each scheduler starts its job with different values:

- **systemd timer:** the job inherits the user manager's environment, and
  settings in the service unit take precedence. Status reads the manager's
  environment from its structured `Environment` D-Bus property (what
  `busctl --user get-property org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager Environment`
  prints), so a value containing spaces is read exactly.
- **cron:** the job inherits the crontab's `NAME=value` lines above its entry
  (cron itself sets `HOME` and no `XDG_STATE_HOME`), and the entry's own
  `env NAME=value` settings take precedence. Install keeps those lines and
  adds the entry below them, so they apply to it. With this crontab the job
  logs to `/home/me/job state/rusty-biscuit-sweep.log`, and status reads and
  tails that file:

  ```text
  MAILTO=me@example.com
  XDG_STATE_HOME="/home/me/job state"
  # rusty-biscuit-sweep (managed by scripts/linux-cargo-sweep.sh)
  0 4 * * * cd /home/me/rusty-biscuit && env SWEEP_TIME_DAYS=14 ... /bin/bash /home/me/rusty-biscuit/scripts/linux-cargo-sweep.sh run
  ```

When the job does not name its log and status cannot read the scheduler's
environment (for example, the user manager refuses its `Environment`
property), status does not guess: it shows
`History unavailable: the log path is unknown: <reason>`, with no `Log` row
and no log tail.

A relative log path names a file only together with the directory the job
runs in, never the one you run status from. Install therefore stores a
relative `SWEEP_LOG` (or a relative Windows `-LogPath`) as an absolute path
under the primary checkout, so `SWEEP_LOG=logs/sweep.log just install-sweep`
from any worktree registers `<primary checkout>/logs/sweep.log`. A
registration that already holds a relative path (in `SWEEP_LOG`,
`XDG_STATE_HOME`, or `HOME`, a launchd output path, or a task's `-LogPath`)
is read relative to the job's own directory: the runner's checkout for a
current Linux job, the registered working directory for a legacy job with
explicit roots, a launch agent, or a scheduled task. When the registration
does not say that directory, status reports
`History unavailable: the log path is unknown: logs/sweep.log is relative and …`
and shows the scheduler's own result alone.

A scheduled run that cannot record its history still cleans up, because
skipping the cleanup would let the disk fill. That holds both when the log
cannot be opened (the path is a directory, or another process holds the file)
and when it stops accepting writes partway through the run, for example
because its volume is full. The run then prints one of these lines on
standard error and exits nonzero even after a clean run, so the scheduler's
`Last result` shows that the run's history is missing or incomplete. A failed
cleanup keeps its own nonzero exit status.

| Message | Platform and cause |
| --- | --- |
| `sweep: history unavailable: could not append to <path>: <reason>` | Linux, WSL2, native Windows: the log could not be opened. The run's output goes to the systemd journal or cron's mail instead (Task Scheduler keeps none) |
| `sweep: history unavailable: could not write to <path>: <reason>` | Linux, WSL2, native Windows: a write to the log failed after it was opened. The rest of the output is dropped, and the log keeps what it received before, without the run's exit line, so status never reads it as a finished run |
| `sweep: history unavailable: could not write to the scheduler output: <reason>` | Linux, WSL2: the log could not be opened, and the journal or cron's mail then stopped accepting output too |
| `sweep: history unavailable: could not write the run's output: <reason>` | macOS: launchd opens the log and hands it to the run, and a write to it failed. launchd sends this line to the same log, so the exit status may be all that remains |

For example, a Linux run whose log volume fills up while it cleans prints the
line below, and `just sweep-status` then shows the systemd timer's
`Last result: exit-code (exit status 1)`:

```text
sweep: history unavailable: could not write to /home/me/.local/state/rusty-biscuit-sweep.log: No space left on device
```

On Linux and WSL2 the runner keeps the log to its newest 1,000 lines once it
passes 2,000. A trim that fails prints
`sweep: <path> was not trimmed: <reason>` and leaves the run's exit status
unchanged, because the run's own result was already recorded.

A manual `just sweep` on Linux or macOS whose output stops accepting writes
also finishes its cleanup, then prints
`sweep: output unavailable: <reason>` and exits nonzero.

On Linux and WSL2 the systemd timer
keeps running after you sign out only when linger is enabled. If the installer
says sweeps may stop after sign-out, an administrator can enable it with
`sudo loginctl enable-linger "$(id -un)"`.

The job is always anchored to the repository's **primary checkout**, whichever
worktree you install from. The registered runner is the primary's
`scripts/linux-cargo-sweep.sh`, `scripts/macos-cargo-sweep.sh`, or
`scripts/windows-cargo-sweep.ps1`, the working directory is the primary
checkout, and no list of checkouts is stored. Each run discovers the live
worktrees again, as a manual `just sweep` does:

```mermaid
flowchart LR
    A["just install-sweep<br/>(from any worktree)"] --> B{"primary checkout has<br/>the current sweep scripts?"}
    B -- no --> R["refused, naming the primary path"]
    B -- yes --> C["job registered:<br/>runner and directory in the primary"]
    C --> D["each scheduled run"]
    D --> E["discover live worktrees<br/>(primary first)"]
    E --> F["sweep their targets,<br/>then stale external targets"]
```

That anchoring gives the schedule these properties:

- **It survives the worktree that installed it.** Removing that worktree does
  not break the job.
- **New worktrees are covered without reinstalling.** A worktree added later is
  swept at the next run.
- **Policy updates arrive with the primary.** The job runs the primary
  checkout's scripts, so pulling a newer revision there updates the scheduled
  policy.
- **Install refuses a primary it cannot use.** When the primary checkout is
  bare, missing, or a stale registration, or its scripts predate the current
  sweep, `just install-sweep` changes nothing and prints the primary's path and
  the files that are out of date, for example
  `the primary checkout lacks the current sweep scripts (scripts/sweep_scope.py). Update the primary checkout at <path> …`.
- **Settings are recorded at install time.** The job carries the `SWEEP_*`
  values of the shell that installed it, or their defaults. To change one,
  reinstall with the new value, for example
  `SWEEP_MIN_FREE_GIB=150 just install-sweep`. Native Windows records its cap
  (`-MaxSizeGB`, 80 GB by default).
- **There is one managed schedule.** Installing replaces any earlier
  registration, and a failed replacement restores the previous one and says
  what is registered now. A replacement counts as failed when the scheduler
  reports it registered but reads it back with another command or directory,
  with a command it cannot fully check (for example
  `the new registration does not read back cleanly: could not read the loaded command: ExecStart.data[1]: …`,
  or on native Windows `the task did not read back as written: Action unknown: Actions[1] is null`),
  or cannot read it back at all. Every command the job runs counts, not only
  the first: a systemd drop-in that adds an `ExecStart` after the sweep fails
  install with `the scheduler reports [[…], ['/bin/false']] in …, expected […] in …`,
  and on native Windows a second action fails it with
  `the task did not read back as written: later actions requested none, registered …`.
  It also fails when the job would run with
  other settings than the ones installed, each named with both values. On
  Linux and macOS these are the `SWEEP_*` settings and `SWEEP_LOG`, read from
  what the scheduler will start the job with, so a systemd drop-in that
  overrides one counts:
  `the new registration runs with other settings: SWEEP_MAX_SIZE requested 80GB, registered 8GB`.
  Settings the installer does not write, such as `PATH`, are not compared.
  On native Windows they are the task's launcher, runner, directory and every
  argument, for example
  `the task did not read back as written: -MaxSizeGB requested 80, registered 8. The previous definition was restored. Now registered: …`;
  with no previous task the new one is removed. Switching between the systemd timer and cron removes
  the other, and the timer is started only after the crontab reads back
  without the sweep line. When the crontab or the timer state cannot be read,
  for example `reading the crontab failed: … Permission denied`, or a systemd
  user manager is running but does not answer, install changes nothing and
  exits nonzero, so cron is never added beside a timer that may still run; only `no crontab for <user>` counts as an
  empty crontab. The line under the marker comment counts as the sweep job
  only when its command has a shape the installer writes, either
  `cd <checkout> && env [NAME=value …] /bin/bash <checkout>/scripts/linux-cargo-sweep.sh run`
  or the older `<checkout>/scripts/linux-cargo-sweep.sh run <root> …`. A
  marker above anything else, such as `10 6 * * * /usr/local/bin/backup`, is
  removed on its own and the line under it is kept; status lists no cron
  entry for it, and uninstall reports `Removed orphaned cron marker.`. An
  older cron line without its marker comment
  (`0 4 * * * <checkout>/scripts/linux-cargo-sweep.sh run <checkout>`) is
  recognized and removed along with the marked one, and every other cron line
  is kept.
- **A rollback is checked, not assumed.** After a failed replacement the
  restored job is read back and compared with the job read before the change:
  every command in order, its directory, and the same settings as above. A difference is
  named with both values instead of being reported as restored, for example
  on Linux
  `sweep: rollback could not restore the previous rusty-biscuit-sweep.timer: it runs with other settings: SWEEP_MAX_SIZE previously 80GB, restored 8GB`
  (a unit file edited without `systemctl --user daemon-reload` returns its
  edited settings when the rollback reloads it), or
  `sweep: rollback could not restore the previous cron entry: …`. On native
  Windows every action is compared, cap arguments included, both to decide
  whether the task a failed replacement left behind is still the previous one
  and to report the restore (`later actions previously none, restored …`), and
  the scheduler's own error is kept:
  `Installing the sweep schedule failed: Access is denied. The previous definition was registered again but reads back differently: -MaxSizeGB previously 80, restored 8. Now registered: …`;
  a restored task that cannot be read is reported as
  `… registered again but could not be read back. Now registered: unknown, …`.
- **On macOS each loaded copy comes back as it was.** launchd keeps a job's
  definition from the moment it was loaded, and `launchctl print` names the
  plist it came from. A job can be loaded in both the `gui/<uid>` and
  `user/<uid>` domains, for example one from an older checkout's plist and one
  from `~/Library/LaunchAgents`. Install first checks that every loaded copy's
  plist still holds that copy's command, working directory, and `SWEEP_*`
  and `SWEEP_LOG` settings, then unloads every copy and loads the new job. If
  loading the new job fails, each domain is reloaded from its own plist, and
  its command, directory, and settings are read back; a domain that comes
  back missing or different is named, for example
  `sweep: rollback could not restore the previous job in user/501: it runs … in …, not … in …`
  or `…: it runs with other settings: SWEEP_MAX_SIZE previously 80GB, restored 8GB`.
  A copy whose plist cannot reload it, because the file is gone or was
  rewritten after loading (an edited cap counts), is never unloaded: install
  exits nonzero before any change, naming the copy, for example
  `the job loaded in gui/501 cannot be reloaded from its property list: <plist> now holds other settings: SWEEP_MAX_SIZE loaded 80GB, file 8GB`.
  Run `just uninstall-sweep`, which removes every copy, then install again.

Run `just uninstall-sweep` to remove the job: the timer and its unit files, the
managed cron lines, the launch agent, or the scheduled task. If a removal
fails, or a job still reads back afterward, it exits nonzero and lists what
is registered now, for example
`sweep: schedule uninstall failed: removing the crontab failed: …` followed by
`Registered now: Cron entry loaded | …`. On Linux the timer and the cron line
are removed independently, so one failing does not keep the other. A
scheduler that cannot be read is left as it is, files included, because a
job may still be loaded there: uninstall names it and exits nonzero, for
example `sweep: schedule uninstall failed: the systemd user manager is running but does not answer: …, so its sweep timer cannot be confirmed removed`
or `… reading the launch agent in gui/501 failed: …`. On macOS the launch
agent's plist is removed only after launchd reads back without the job.

### Repair a schedule that cannot start

A schedule registered by older scripts points at the worktree it was installed
from. Once that worktree is removed, the job can stay loaded while every run
fails, and `just sweep-status` shows it:

```text
Schedule: Systemd timer loaded | Next Wed 2026-12-02 04:26:00 UTC | Last result: failed with exit status 203/EXEC
    Cannot start: runner missing: ~/wt/rusty-biscuit/old-branch/scripts/linux-cargo-sweep.sh
    Cannot start: working directory missing: ~/wt/rusty-biscuit/old-branch
    Runner     ~/wt/rusty-biscuit/old-branch/scripts/linux-cargo-sweep.sh
    Directory  ~/wt/rusty-biscuit/old-branch
    Roots      ~/wt/rusty-biscuit/old-branch (registered explicitly; the manual preview covers every worktree)
    Settings   SWEEP_TIME_DAYS, SWEEP_MAX_SIZE, … inherited from the scheduler: unknown
```

Repair it on that machine:

```bash
git -C ~/coding/rusty-biscuit pull   # 1. bring the primary checkout up to date
just install-sweep                   # 2. from any worktree; re-anchors the job in the primary
just sweep-status                    # 3. confirm
```

```mermaid
flowchart TD
    S["sweep-status shows<br/>Cannot start, or Roots …"] --> U["update the primary checkout<br/>git -C &lt;primary&gt; pull"]
    U --> I["just install-sweep"]
    I -->|refused: primary has older scripts| U
    I --> V["just sweep-status"]
    V --> OK["Runner and Directory in the primary,<br/>no Cannot start lines"]
```

After the repair the schedule line has no `Cannot start` or `Roots` details,
and `Runner` and `Directory` name the primary checkout. The same three steps
apply on native Windows, where the blockers read `Launcher missing`,
`Runner missing`, and `Directory missing`, and `just sweep-status` lists each
as `Startup blocked: …`. A bare launcher name such as `powershell.exe` is
looked up when the task starts, so status does not check it.

## Sweep script

**What:** Every scheduler and `just sweep` on Linux, WSL2, and macOS run the
same policy through `scripts/sweep.sh`; the scheduled runners
(`scripts/linux-cargo-sweep.sh`, `scripts/macos-cargo-sweep.sh`) only add the
log and the Cargo `PATH`. Native Windows applies its own policy, described in
[Native Windows policy](#native-windows-policy).

**Frequency:** See [Install the local schedule](#install-the-local-schedule).

**Scope:** Every live worktree of the repository, or the directories you name;
see [Which checkouts a sweep covers](#which-checkouts-a-sweep-covers).

**Strategy — four escalating passes, most-targeted first:**

```bash
# For each selected checkout in order: passes 1-3 on each of its targets, then its caps.
# Passes 2-4 run from the owning project with CARGO_TARGET_DIR=<target>, never -r.
# When their combined size per target exceeds SWEEP_INCREMENTAL_MAX_GIB (default 15):
rm -rf <target>/**/incremental <target>/**/incremental.kache-auto
cargo sweep --time 14        <project>   # drop artifacts untouched >14 days (SWEEP_TIME_DAYS)
cargo sweep --installed      <project>   # drop artifacts from uninstalled toolchains
# Every sweep uses a size cap, oldest-first:
cargo sweep --maxsize 200GB  <project>
# Below SWEEP_MIN_FREE_GIB (default 100 GiB) on the target's volume, use 120GB instead:
cargo sweep --maxsize 120GB  <project>
```

Plus a `[census]` line logging the 10 largest selected targets before sweeping, and,
on macOS, `tmutil thinlocalsnapshots` afterwards so freed blocks actually return to the volume.

The age pass runs before the toolchain pass on purpose. `cargo sweep` judges
an artifact's age, and the size cap's oldest-first order, from the access times
of its fingerprint files, and `--installed` reads every fingerprint, even with
`--dry-run`. Run first, it would make every artifact look freshly used.

The preview writes nothing to a target, timestamps included. Its toolchain
estimate runs the real `cargo sweep --installed --dry-run` on a temporary
copy: the fingerprint files are copied without changing their access times
(Linux opens them with `O_NOATIME`; macOS clones them, which only works
within one APFS volume), and the other entries the pass can remove are copied
by name only. On macOS, when the temporary directory is on another volume than
the target, the copy goes in a hidden `.sweep-preview-…` directory in the
highest directory you can write on the target's volume, such as
`/Volumes/coding`, and is removed when the estimate is done. It is never
placed inside the target.
For example, a target last built 40 days ago shows its artifacts under
`Artifacts older than 14 days` in the preview, and a `just sweep` straight
after that preview removes them. When a fingerprint cannot be copied that way
(on Linux, a file owned by another user; on macOS, a target whose volume has
no directory you can write outside the target), that target is listed under `Estimate
incomplete` for `Artifacts from removed toolchains`, and the preview exits 1.
The same happens when the temporary copy's directory cannot be created at
all, for example because the temporary directory is full or not writable;
**Not assessed** then names the target and where the copy was to go. Every
other pass is still estimated:

```text
Not assessed:
  ~/coding/rusty-biscuit/target: the toolchain estimate's scratch copy of its fingerprints could not be created in the system temporary directory: [Errno 28] No space left on device: '/tmp/.sweep-preview-k2j9x1'
Estimate incomplete for ~/coding/rusty-biscuit/target (Artifacts from removed toolchains).
```

If the copy cannot be removed after the estimate, the estimate still counts
and the exit status does not change; a **Scratch not removed** section names
the leftover `.sweep-preview-…` directory so you can delete it yourself.

A run puts the fingerprints' access times back after its toolchain pass, so
the size cap, and the next preview or run, see when each artifact was really
last used. It covers every fingerprint the pass reads, at any depth below the
target, including those of another checkout's target nested inside it (for
example `~/.cache/shared/dest/linked` under `~/.cache/shared`), so cleaning
the outer target does not make the inner checkout's artifacts look newly
used. If that is refused, for example because another user owns the
files, the run skips that target's size cap rather than evict by the wrong
order, names the target under `These parts were left unassessed:` with
`fingerprint access time(s) refreshed by the toolchain pass could not be put
back`, and exits 1.

Passes 2–3 do the routine work (50–100+ GiB per run historically). Pass 4 caps
each target at 200 GB regardless of available disk space, tightening to 120 GB
below 100 GiB free. Cargo does not refresh artifact mtimes when it reuses them,
so size-based eviction can discard reusable dependencies and require restores or
recompilation. The larger unconditional cap limits that cost on roomy volumes
while preventing unbounded growth. Set `SWEEP_HARD_MAX_SIZE` to tune the
unconditional cap, `SWEEP_MAX_SIZE` for the pressure cap, and `SWEEP_MIN_FREE_GIB`
for the free-space floor. These are sweep-time limits; builds can exceed them
between sweeps.

A cap accepts exactly the sizes `cargo sweep --maxsize` reads, and the
preview, the run, and `just install-sweep` all check it before any other work:

| Spelling | Example | Meaning |
| --- | --- | --- |
| number and unit | `1.5GB`, `100MiB`, `1 GiB`, `5gb` | Units are B, KB, MB, GB, TB, PB, … (decimal) and KiB, MiB, GiB, TiB, … (binary), in any letter case, except that cargo-sweep reads exactly `KB` as KiB (`kB`, `kb`, and `Kb` are 1000 bytes) |
| whole number alone | `500` | MiB (cargo-sweep multiplies by 1024 × 1024) |
| surrounding spaces | `" 200GB "` | Trimmed, then used as `200GB` |
| unset or empty | | The default |

A misspelled unit (`120bogus`), a decimal without a unit (`1.5`), a sign
before a unit (`-5GB`), a whole number with spaces around it (`" 500 "`, which
cargo-sweep also refuses), or a whole number too large to multiply into bytes is
refused with the variable and value named, for example
`sweep: SWEEP_MAX_SIZE must be a size cargo-sweep accepts, … got: '120bogus'`,
and the command exits 2 before discovery, cleanup, or schedule registration.
`SWEEP_TIME_DAYS` and `SWEEP_ORPHAN_DAYS` are likewise refused above the
number of days whose seconds fit in 64 bits, which cargo-sweep would
otherwise wrap into a much shorter age.

**The cap is chosen per target from its own volume.** A sweep reads the free
space of the volume that holds each target just before that target's cap, so
space already reclaimed by earlier passes and by earlier checkouts on the same
volume counts toward the floor. The preview projects the same choice from the
volume's free space plus its estimated savings so far. Targets on different
volumes are judged independently. When free space cannot be read, the tighter
`SWEEP_MAX_SIZE` cap applies. Native Windows keeps its size-only 80 GB cap and
does not switch on free space.

**Pass 5 — stale external targets (added 2026-08-02).** Runs once per sweep, after every
checkout's passes:

```bash
rm -rf <dir>   # cargo CACHEDIR.TAG + nothing in its top levels newer than SWEEP_ORPHAN_DAYS
               #   (default: SWEEP_TIME_DAYS)
               # searched one or two levels below each SWEEP_ORPHAN_DIRS entry
               #   (colon-separated; default: ${XDG_CACHE_HOME:-~/.cache})
```

Passes 1–4 reach only the targets Cargo reports for the selected checkouts. A build invoked
with an explicit `--target-dir` elsewhere — what agent sessions and one-off benchmark runs do
routinely — lands outside every checkout under an arbitrary name, and before this pass existed
nothing saw it. On the WSL host three such directories (`~/.cache/rb-wsl-target`,
`~/.cache/rusty-biscuit-claudine-linux-target`, `~/.cache/rusty-biscuit-claudine-linux-native-target`)
reached **119 GiB** and took `/` to 92% full while `just sweep` reported success on every run.

Candidates are identified by the `CACHEDIR.TAG` Cargo writes into every target dir (matched on
its `created by cargo` line, so another tool's cache tag is not a candidate). A stale candidate
that nothing in scope uses is not worth sweeping incrementally, so the whole directory goes. A
candidate is kept, and listed with its reason, when it:

- was touched within the age limit;
- is inside a Git checkout or contains one, so a standing clone under `~/.cache` (such as
  `~/.cache/rb-p7/repo`) is never removed by this pass;
- overlaps a selected or registered worktree, any target those worktrees resolve to (including
  an external or shared configured target), or `$CARGO_TARGET_DIR`;
- cannot be confirmed safe, for example because a path is unreadable. Only this case marks the
  sweep incomplete.

A directory within the searched depth that cannot be listed, or a `CACHEDIR.TAG` that cannot be
read, is kept the same way: the preview lists it as `Kept <path>: cannot search for stale targets`,
`cannot check for a Cargo marker`, or `cannot confirm it is Cargo output`, a run logs it as
`[orphan] <path> left in place: …`, and both exit 1, because a stale target behind it cannot be
ruled out.

When discovery reported a problem with any checkout, the whole pass is skipped (the preview
marks it not assessed): an unassessed checkout may configure a target the pass could not
protect.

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
20 GiB and triggers cleanup even though neither alone exceeds 15 GiB. When part of a target
cannot be searched, the caches that were found are still measured and removed over the limit, but
the pass is not listed as applied: the run logs `[incremental] <target>: not every directory could
be searched for incremental caches` and exits 1, and the preview marks that target's estimate
incomplete. Kache's adaptive
incremental compilation can create managed state even when ordinary Cargo
incremental directories are absent.

### Native Windows policy

`scripts/windows-cargo-sweep.ps1` provides the Windows policy and scheduler
integration. It selects checkouts and targets the same way as the Unix sweep
(every live worktree, or the one `-RepoRoot`), and applies one pass: an 80 GB
size cap on each target (`-MaxSizeGB`). It skips safely while Cargo, rustc,
Clippy, or a linker is active, and logs each target's free space and the
per-volume change to `%LOCALAPPDATA%\rusty-biscuit\logs\cargo-sweep.log`.
Every run that is not `-DryRun` ends with one outcome line in that log, even
when it stops before cleanup: `sweep finished`, `sweep incomplete`,
`Sweep deferred`, or `sweep failed` (for example
`sweep failed before cleanup: cargo-sweep is not installed at …`). The
schedule status reports the last of these as `Last logged`. Run
`just install-sweep` once to register the current-user task for every
day at 04:00 (see [Install the local schedule](#install-the-local-schedule)).
Inspect it with `just sweep-status`. The daily task is a
backstop: this target has grown by more than 50 GiB between two scheduled runs,
so schedule frequency alone cannot guarantee headroom.

The shared Cargo gate recipes also run `scripts/storage-preflight.sh`. It is a
no-op off Windows. Below 50 GiB free on Cargo's actual target volume, it first
runs the native 80 GB artifact cap on the checkout the build runs from, and only
that checkout (`-RepoRoot`), then measures again; it refuses to start only
when that reclaim cannot restore the required headroom. A build outside any Git
checkout skips the automatic reclaim and says so. With the current volume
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

- `cargo-sweep`'s `GB` unit is **decimal** → 200GB = **186.3 GiB**, 120GB = **111.8 GiB**. An unsuffixed number is MiB.
- Reference: a clean full workspace build+test (`just test`, 72 packages) = **71 G**, already with
  `debug = "line-tables-only"`. So ~41 GiB of headroom above a legitimate pre-release run.
- Sized from the sweep log, not a guess: single-target reclaims have hit 107 GiB, and live targets
  were observed at 222 G (`darkmatter`) and 135 G (`claudine`).
- **Do not size a cap from a partial build.** My first estimate of 20GB came from `sniff` (one
  package area only) and would have fought every full build.
- Every sweep applies a 200 GB cap (`SWEEP_HARD_MAX_SIZE`), regardless of free
  space. Below 100 GiB free (`SWEEP_MIN_FREE_GIB`), it uses the tighter 120 GB
  cap (`SWEEP_MAX_SIZE`); unreadable free space also selects the tighter cap,
  and so does, in the preview, a volume whose projection is `Incomplete`.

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
  per edit-rebuild. Sweep is scheduled here **daily 04:00** by a systemd user timer (cron was
  used earlier; `just sweep-status` shows which is registered), logging to
  `~/.local/state/rusty-biscuit-sweep.log`. It covers every live worktree of
  `~/coding/rusty-biscuit`; the standing `cross-check` clones and any other independent clone
  are outside the scheduled scan. Two host constraints to know:
  - `~/.config` is a **read-only CIFS mount** (`//192.168.100.97/config`, `uid=0,gid=0`), so
    `just install-kache` reports (no longer fails on) its config-seeding step — and on this host
    init's config write cannot land either, which is one more reason the probe keeps it off — and
    `~/.config/systemd/user` is unavailable, which is why this host first used cron. The installer
    now writes the user units to `~/.local/share/systemd/user` (local disk), so a working user
    manager is enough for the timer. The kache store sits at kache's own 50 GiB default cap.
  - The volume reported **200 G**, with 101 G available on 2026-10-06; the
    retained kache store was 44.9 GiB. A 120GB target backstop must account for
    that store and the rest of the system, not just target bytes.
- **build-win** (ext4 in WSL2) — kache deferred. Hardlink mode means the store is a real second copy,
  and there's one worktree so nothing to dedup against. If adopted: `local_max_size` ~30GiB against
  its 196 G filesystem, or give it a btrfs/XFS-reflink second VHDX (the ext4 probe does not
  qualify, so init leaves kache off there).
  Sweep is scheduled **inside the WSL guest** by a systemd user timer, **daily 04:00** with
  `Persistent=true`, logging to `~/.local/state/rusty-biscuit-sweep.log`. Three things to know:
  - The Windows Task Scheduler policy on the same machine does **not** cover this. It sweeps the
    Windows checkouts' targets and cannot see the guest's ext4 filesystem, which is where the
    guest's `target/` actually lives. Until
    2026-08-02 the guest had no schedule at all and reached 92% full.
  - `Persistent=true` is the point of choosing a timer over cron here: a dev box is routinely
    powered off at 04:00, and cron silently skips those days rather than catching up at next boot.
  - `systemctl --user enable` **fails** on this host — it writes its `.wants` symlink under
    `~/.config`, a CIFS mount with no symlink support. The units therefore live in
    `~/.local/share/systemd/user` (local disk) and `just install-sweep` links them into
    `timers.target.wants/` there by hand, which systemd honors identically.
- Install the latest release (floor **0.23.0**) by hand where wanted, not a package-repo
  default (`just install-kache`). Verify with the two-directory test:
  build a small crate in dir A, copy to B, `rm B/target`, rebuild — B should hit every entry and
  the store should not grow.

## Files and backups

```
scripts/sweep.sh                    (version-controlled; Unix entry point for `just sweep` and the schedulers)
scripts/sweep-report.py             (version-controlled; Unix policy, preview, and cleanup)
scripts/sweep_scope.py              (version-controlled; Unix worktree and target discovery)
scripts/sweep-host.sh               (version-controlled; local, SSH, and `all` dispatch for the just recipes)
scripts/sweep-schedule.py           (version-controlled; Unix `just install-sweep`, status, uninstall)
scripts/linux-cargo-sweep.sh        (version-controlled; Linux/WSL2 scheduled runner)
scripts/macos-cargo-sweep.sh        (version-controlled; macOS scheduled runner)
scripts/windows-cargo-sweep.ps1     (version-controlled; Windows runner, with windows-sweep-*.ps1)
scripts/wsl-vhdx-compact.ps1        (version-controlled; `just install-wsl-compact`)
~/Library/LaunchAgents/com.ken.rusty-biscuit-sweep.plist            [Mac schedule; written by `just install-sweep`]
~/Library/Logs/rusty-biscuit-sweep.log                              [Mac log]
~/.local/bin/rusty-biscuit-sweep.sh                      (+ .bak)   [Mac; legacy hand-made wrapper]
~/.config/kache/config.toml                                         [Mac; unwritable on build-linux]
~/.local/share/systemd/user/rusty-biscuit-sweep.{service,timer}     [Linux/WSL2 systemd schedule]
crontab -l  (marker comment + one line)                             [Linux/WSL2 cron fallback]
~/.local/state/rusty-biscuit-sweep.log                              [Linux/WSL2 log]
Task Scheduler: RustyBiscuit-CargoSweep                             [Windows schedule]
%LOCALAPPDATA%\rusty-biscuit\logs\cargo-sweep.log                  [Windows log]
```

The Mac launchd wrapper in `~/.local/bin` and the `.bak` copies predate `scripts/sweep.sh` and
remain unversioned. A launch agent written by `just install-sweep` runs the primary checkout's
`scripts/macos-cargo-sweep.sh` directly, so once the agent is reinstalled nothing runs that
wrapper. Every scheduler entry is now generated by `just install-sweep` and carries no roots
list; the only host-specific piece left is which scheduler holds it.
