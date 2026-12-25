---
name: kache
description: Expert knowledge for kache (Kunobi), the content-addressed Rust/C++ build cache that wraps rustc and restores artifacts via reflink, hardlink, or copy. Use when installing or configuring kache, sizing or cleaning its store, wiring S3/MinIO/R2 or GitHub Actions caches, diagnosing misses or slow keying, evaluating kache for macOS/Linux/Windows/WSL filesystems, interpreting storage-layout warnings, or comparing it with Cargo incremental compilation, sccache, cargo-sweep, and cargo clean.
---

# kache

## Evaluation workflow

Before recommending adoption, removal, or a storage-mode override:

1. Run `kache --version`, `kache doctor`, and `kache stats --since 24h`.
2. Run a longer stats window when history exists; identical 24-hour and 7-day totals often mean the
   cache is new, not that the hit rate is steady state.
3. Record the store and target filesystems, store size and cap, representative `target/` size,
   volume free space, worktree count, remote-cache status, and whether builds are clean-build,
   cross-worktree, or edit-compile loops.
4. Judge value by compile-cost-weighted hit rate, time saved, disk consumed, and workflow fit.
   `doctor` proves wiring and integrity, not usefulness.
5. Separate hits, misses, passthroughs, and duplicates. A duplicate avoids storing another physical
   blob only after compilation; it is not a cache hit and saves no compiler work.
6. Make the recommendation for the measured host. Do not generalize an NTFS result to APFS,
   btrfs, XFS-reflink, ReFS, or even Linux ext4.

Read [platforms.md](platforms.md) for restore semantics and
[when-not-to-use.md](when-not-to-use.md) before making an adoption decision.

## What it is, in one paragraph

kache is a drop-in `RUSTC_WRAPPER` (and `cc`/`c++` wrapper) that intercepts every compiler
invocation, computes a **blake3 content-addressed key** from rustc version, source, dependencies,
flags, target triple and features, and stores the resulting artifact **once** in a local store.
Cache hits restore through a reflink where the filesystem supports it, a hardlink where that is
safe, or an independent copy otherwise. Reflinks and hardlinks let worktrees share physical
storage; copies do not. An optional daemon syncs the store to S3-compatible object storage for
sharing across machines and CI. Apache-2.0.

## Mental model — five facts that decide most questions

1. **The filesystem and OS decide the economics.** Reflink/block-clone filesystems (APFS, btrfs,
   XFS-with-reflink, ReFS Dev Drive) get zero-copy restores with independent files. Linux ext4
   normally hardlinks restored immutable artifacts. Windows NTFS defaults to independent copies
   because its shared hardlink attributes make the safe hardlink path unsuitable for general
   builds. See [platforms.md](platforms.md).
2. **Incremental behavior depends on the Kache version.** Older releases strip Cargo's
   incremental rustc flag. Kache v1.2.2 enables adaptive incremental compilation by default for
   changed local crates, using isolated `incremental.kache-auto` state. Do not infer that
   incremental state is absent merely because Kache is active. `scripts/sweep.sh` applies the
   one combined size limit per target to this managed state and Cargo's `incremental` directories.
   Older incremental-disable guidance in the topic pages needs version checking.
3. **It caches dependencies, not everything.** rlibs, rmetas, dylibs, cdylibs, and proc-macros are
   cacheable. User-facing binaries and test harnesses are skipped by default; link and unsupported
   compiler shapes still pass through. So `target/` continues to grow.
4. **Store and target budgets are separate.** The repository sweep caps each target at
   200 GB, or 120 GB below 100 GiB free on that target's volume (80 GB on native Windows),
   independently of the Kache store budget.
   Targets can grow beyond those limits between sweeps.
5. **A huge `target/` makes kache slow.** Per-crate file operations degrade badly on enormous
   trees — measured at ~18 s/crate keying on a 957k-file `target/deps`, versus ~30–170 ms on a
   clean one. Target hygiene remains necessary *for speed*, not just disk.

## rusty-biscuit ruling (2026-09-09; superseded 2026-09-23)

`just init` owns the kache host setup end to end through the `_ensure-kache`
recipe (`fixes/2026-09-23-ensuring-kache-support`): a filesystem qualification
probe (`scripts/kache-host.sh` — device ids plus clone probes, never the OS name)
decides, and on a qualifying host init installs or upgrades to the latest release,
writes store placement (`[cache] local_store` + `ignore_env = true` into the user
config via `scripts/kache-config-merge.py` — the config file is the single source
of truth), owns the daemon lifecycle (installed, running, restarted on binary or
config change), and **activates last** (`[build] rustc-wrapper = "kache"` in
`$CARGO_HOME/config.toml`, or the legacy `$CARGO_HOME/config` when it exists, because Cargo
then ignores `config.toml`; a tracked wrapper stays forbidden), then reports
`activation INCOMPLETE` — never success — when an env or repository/parent
wrapper outranks that entry, or when the winning kache-named wrapper does not
resolve to the verified `kache` on `PATH` (a missing path fails every build). A pre-activation
failure leaves kache off with WARNING lines while init completes — including a `KACHE_CONFIG`
in init's shell or the daemon's environment, which bypasses the user config. Non-qualifying
filesystems (ext4, NTFS, WSL's ext4-in-VHDX): init never installs kache and names
the reason; a below-floor install there upgrades only after interactive
confirmation, binary-only (`just install-kache true`). APFS/btrfs/XFS-reflink/ReFS
qualify when the clone probe passes. A `target/` is always wrapped or never
wrapped — Unix cross-check clones explicitly export `RUSTC_WRAPPER=""` and
`RUSTC_WORKSPACE_WRAPPER=""` (empty values win over config files and host shims).
On the non-qualifying Linux rig, the automatic cold-build Cargo shim was removed
on 2026-10-06; older clones can retain cache hardlinks. See the `os` skill
[host repair guidance](../os/build-hosts.md#compiler-cache-on-the-hosts). Version floor `.github/kache-min-version` = **0.23.0** (the
measured line; a check, never a pin). `just kache-status` reports the same probe
facts init used and exits non-zero on drift while active. Details:
`docs/kache-strategy.md`, `docs/initialization.md`.

The worktree-restore promise has a real-cache test: `just test-real` in
`tools/` runs `real_kache_worktree_restore`, which builds a committed fixture
in two successive `git worktree`s against a scratch store and a test-owned
`kache daemon run` (scratch `HOME`/`XDG_CONFIG_HOME`, `local_store` +
`ignore_env`), then asserts B's hits and an unchanged artifact tree. It skips
without kache or a cloning filesystem (`BISCUIT_KACHE_REAL_REQUIRED=1` fails
instead). Without a daemon, `kache stats` tries to start one itself.

## Fast decision checklist — does kache fit this host?

**Strong yes:**
- Multiple git worktrees of the same repo (the flagship case — one blob, many links)
- Reflink-capable filesystem (APFS, btrfs, XFS-reflink, ReFS; ZFS 2.2+ with
  `block_cloning` — verify)
- CI runners, or several machines building the same target triple → S3 sharing
- Heavy dependency graphs where deps dominate compile time (tokio, kube, tauri)

**Marginal:**
- Single worktree on Linux ext4 — store ingestion costs a second copy, although hits can restore
  by hardlink. It can still buy cheap re-cleaning and remote sharing.
- Windows NTFS with strong measured cache reuse — every safe restore is a copy, so budget both the
  store and restored target bytes.
- Tight disk where the store's cap would compete with `target/` for the same volume

**No:**
- Workflows that depend on incremental compilation for a fast inner loop
- Link-dominated builds (many binaries/test executables) — those aren't cached
- C/C++-only projects needing *remote* sharing (C/C++ caching is local-only)
- Windows NTFS with one worktree, no remote, low weighted hit rate, and limited free space

Details and the reasoning in [when-not-to-use.md](when-not-to-use.md).

## Quick reference

| Task | Command |
| --- | --- |
| Set up (cargo wrapper + daemon service) | `kache init` / `kache init -y` / `kache init --check` |
| Health check — **always start here** | `kache doctor` |
| Cache stats | `kache stats --since 24h` |
| Live dashboard | `kache monitor` |
| List entries | `kache list --sort size` (or `name`, `hits`, `age`) |
| Why did this crate not hit? | `kache why-miss <crate>` |
| Bounded cleanup (LRU) | `kache gc` / `kache gc --max-age 7d` |
| Remove `target/` dirs under cwd | `kache clean --dry-run` then `kache clean` |
| Wipe cache | `kache purge` / `kache purge --crate-name <c>` |
| Remote sync | `kache sync` / `--pull` / `--push` / `--dry-run` |
| Record manifest for prefetch warming | `kache save-manifest --namespace <ns>` |
| Build report | `kache report --format markdown --since 7d` |
| Daemon | `kache daemon start\|stop\|restart\|install\|uninstall\|log\|run` (no `status` — use `doctor`) |
| Edit config | `kache config` |

## Key references

- [Installation, per OS](installation.md) — mise, brew, apt, AUR, winget, scoop, choco, cargo;
  the macOS hardened-runtime `DYLD_*` trap and its ad hoc re-sign
- [Platform & filesystem variance](platforms.md) — reflink vs hardlink, per-OS paths and daemons
- [Configuration best practices](configuration.md) — store sizing, gc policy, keying speed;
  the store precedence stack and the `KACHE_CONFIG` trap (`ignore_env` does not gate the
  config-file selector)
- [Release-specific behavior](versions.md) — observed defaults, diagnostics, and defects by version
- [Remote object storage](remote-cache.md) — S3/MinIO/Ceph/R2, warm vs sync, CI
- [When not to use kache](when-not-to-use.md) — honest limits and the incremental tradeoff
- [Online resources](resources.md) — where to look when this skill is not enough

## Operating rules I follow

- **Run `kache doctor` *and* `kache stats` before diagnosing anything.** `doctor` catches wiring
  faults (daemon unreachable, stale locks, wrapper not wired, store paths). `stats` is what reveals
  whether kache is actually *earning its keep* — a green doctor with a 13% hit rate is a failing
  cache. Judge by hit rate, weighted-by-compile-cost, and time saved, not by health checks.
- **Treat key proliferation as a distinct failure mode.** Many recent, zero-hit entries for one
  crate usually mean compiler, profile, feature-unification, generated-input, or dependency-graph
  churn. More store capacity cannot make incompatible keys reusable.
- **Verify the effective Cargo home before believing a missing-wrapper diagnosis.** `HOME` and
  `CARGO_HOME` select the Cargo config that declares `rustc-wrapper`; agent sandboxes and tools can
  shadow either one. Compare the effective paths with the intended host paths before repairing or
  reinitializing kache.
- **Measure disk context.** Compare store size, representative target size, configured cap, and
  volume free space. Reject a cap that exceeds realistic headroom even when hit rates are good.
- **Never assume the restore mode.** Reflink support depends on the filesystem *as mounted*, not
  just the OS. `doctor` reports the store filesystem in current releases, but the actual affected
  output path and platform fallback still decide whether a restore reflinks, hardlinks, or copies.
- **Do not recommend Windows hardlinks casually.** `[cache] windows_hardlink = true` trades safety
  for deduplication on NTFS. A restored output that is deleted or rewritten can fail or corrupt the
  shared store blob; keep the safe copy default unless the build's output lifecycle is proven.
- **Separate host policy from repository policy.** A tracked Cargo wrapper affects every developer
  OS. Prefer explicit CI activation and host-local opt-in when filesystems differ across the team.
- **Size `local_max_size` against the volume**, not by habit. A store that thrashes at its cap
  evicts fresh entries before they can score a hit, which is worse than a smaller working set.
- **Keep `target/` small even with kache** — for keying speed. This is the least obvious operating
  requirement and the easiest to get wrong.
- **Change codegen flags before warming the cache.** Flags are in the blake3 key, so a profile
  change invalidates entries and repopulates the store.
- **Don't recommend kache as a fix for a single unbounded `target/`.** It reduces what accumulates
  and makes cleanup cheap, but the growth of one build tree is a cargo problem.
