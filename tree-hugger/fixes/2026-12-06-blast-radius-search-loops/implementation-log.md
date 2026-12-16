---
spec: tree-hugger/fixes/2026-12-06-blast-radius-search-loops/spec.md
plan: tree-hugger/fixes/2026-12-06-blast-radius-search-loops/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages: []
message-to-agent: |-
    Phase 1 evidence lives in the ignored directory
    target/blast-radius-search-loops-evidence/ under the session root ($E).
    Do not delete or rebuild it: Phase 4 compares against it.
    - $E/bin/hug-before is the predecessor; $E/bin/hug is the stable invocation path and is
      currently a copy of hug-before. Phase 4 puts hug-after there.
    - Phase 4 restore: with no hug process open, copy $E/db/primed-backup.db over $E/db/hug.db
      and delete $E/db/hug.db-wal and $E/db/hug.db-shm; restore $E/capture/index into
      $E/snapshot/.git/index (run_reports.py also does that check itself).
    - Rerun the reports with `python3 -I $E/scripts/run_reports.py $E warm-after $E/db/hug.db
      --time darkmatter/lib` (labels never overwrite) and compare with $E/reports/warm-before
      (SHA256SUMS there). Sample: `python3 -I $E/scripts/sample.py $E run after`, compare with
      $E/sample/out/before.
    - claudine/cli exits 1 in the baseline by design (its base loop_run.rs is unanalyzable); the
      after run must match that status.
    - Warm darkmatter/lib took 291.5 s at load ~3-4. The workload is larger than the spec's
      (2,618 tracked + 11 untracked paths differ from the base; HEAD advanced).
    - The worktree carries 117 uncommitted entries from earlier, unrelated work
      (claudine/darkmatter/simplified-schema), so the full-tree affected_scope output lists those
      packages; this fix's own changes are in tree-hugger only.
---

# Implementation Log for 2026-12-06-blast-radius-search-loops (4 phases)

## Phase 1

Phase 1 changed no tracked file other than the plan and this log. Everything
it produced lives under the ignored evidence directory
`target/blast-radius-search-loops-evidence/` (session root
`/home/build/wt/rusty-biscuit/feat-fix-sequence`, abbreviated `$E` below).

### Evidence directory layout

| Path | Contents |
| --- | --- |
| `$E/bin/hug-before` | predecessor release binary (sha256 `7a4e3e81…f1f3`) |
| `$E/bin/hug` | stable invocation path; currently a copy of `hug-before` |
| `$E/snapshot/` | standalone frozen Git fixture (the workload) |
| `$E/capture/` | captured index, listings, diffs, status, `summary.json`, per-path `observations.json` |
| `$E/db/hug.db` | the report database (WAL); now warm |
| `$E/db/primed-backup.db` | SQLite backup taken after the priming run; restore this for Phase 4 |
| `$E/reports/prime/`, `$E/reports/warm-before/` | seven reports: `.stdout`, `.stderr`, `.status`, plus `run.json` |
| `$E/sample/repo`, `$E/sample/out/before/` | small CLI loader fixture and its 12 raw outputs |
| `$E/scripts/` | `freeze_workload.py`, `run_reports.py`, `sample.py` (rerunnable; they refuse to overwrite) |
| `$E/logs/` | `build.log`, `build-info.txt`, `phase1-just-test.log` |

### Build Baseline

- Source HEAD `d3cca328d4a28b247878a949246a05b22748eb9e`. The worktree had
  117 uncommitted entries from earlier work, but none in `hug`'s path
  dependency closure (tree-hugger, tree-hugger-cli, biscuit-file,
  biscuit-hash, biscuit-terminal, renderable, sniff), so the binary is HEAD's
  source.
- Toolchain rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1.
- Command: `cargo build --locked --release -p tree-hugger-cli --bin hug`
  (target dir from `cargo metadata`: `<session root>/target`), 54 s. Built
  before any production edit.

### Freeze Workload

- Fixture: `$E/snapshot`, detached HEAD `d3cca328d4a28b247878a949246a05b22748eb9e`,
  base `ae1fd0feadd47269fc548b62c76e23d27cfe8b41`. Private copy of the
  948 MB object database, the worktree's active index, `info/exclude`
  (no shared index exists; `core.splitIndex` unset).
- Copied the union of `ls-files --cached --others --exclude-standard -z` and
  both `ls-tree -r --name-only -z` listings: 22,851 paths (22,726 index
  entries, 11 nonignored untracked, 114 absent tracked paths preserved as
  absent, 255 symlinks). Bytes, modes and symlink targets verified per path;
  staged diff, worktree diff, untracked list and porcelain status (117
  entries) are identical between source and fixture.
- Workload counts: 2,618 tracked paths differ from the base in the working
  tree (1,487 Rust), plus 11 untracked (2 Rust). This is larger than the
  spec's 1,459 / 799 and planning's 1,488 / 825 because HEAD advanced since
  (2,496 committed differences base→HEAD).
- The index copy was byte-identical; the first verification `git status`
  then refreshed its stat data even with `GIT_OPTIONAL_LOCKS=0` (entries
  unchanged, only ctime/mtime fields). The pristine index is kept at
  `$E/capture/index` (sha256 `fdc48354…3975`) and restored into the fixture;
  `run_reports.py` compares the fixture index to it before and after every
  report and restores it if needed (no events in either report run).

### Capture Reports

- Command, from `$E/snapshot/<pkg>`:
  `$E/bin/hug blast-radius --base ae1fd0feadd47269fc548b62c76e23d27cfe8b41 --depth 2 --json`
  with `RAYON_NUM_THREADS=4 NO_COLOR=1 TREE_HUGGER_DB=$E/db/hug.db`, packages
  in the plan's order. Runner: `python3 -I $E/scripts/run_reports.py $E <label> $E/db/hug.db [--time darkmatter/lib]`
  (it refuses an existing label, so Phase 4 uses a new one such as `warm-after`).
- Priming run (fresh database) → `$E/reports/prime/`. Then, with no `hug`
  process alive, `sqlite3.Connection.backup` (Python; the host has no
  `sqlite3` CLI) wrote `$E/db/primed-backup.db` (integrity `ok`, WAL mode).
  To restore: with no reader open, copy it over `$E/db/hug.db` and delete
  `hug.db-wal` and `hug.db-shm`.
- Warm baseline → `$E/reports/warm-before/`. Every stdout, stderr and status
  is byte-identical to the priming run.

| Package | Status | Changes | Files searched | Dependents | Prime (s) | Warm (s) |
|---|---|---|---|---|---|---|
| `darkmatter/lib` | 0 | 6,394 | 1,178 | 53,777 | 344.0 | **291.5** (timed sample) |
| `claudine/cli` | 1 | 4,060 | 793 | 10,014 | 85.1 | 39.1 |
| `claudine/lib` | 0 | 2,809 | 851 | 19,743 | 104.3 | 69.6 |
| `darkmatter/dmls` | 0 | 2,090 | 255 | 10,767 | 38.1 | 20.1 |
| `darkmatter/cli` | 0 | 1,347 | 245 | 3,505 | 18.1 | 7.3 |
| `simplified-schema/lib` | 0 | 959 | 201 | 8,211 | 23.9 | 12.5 |
| `renderable` | 0 | 4 | 85 | 36 | — | 0.6 |

- `claudine/cli` exits 1 by design: its base version of
  `claudine/cli/src/commands/compose/loop_run.rs` has a syntax error
  (`base_unanalyzable`), which the docs' exit-status rules make a run
  failure; the report is still complete. The final comparison must see the
  same status.
- Timing: one `time.monotonic()` sample around the warm `darkmatter/lib`
  process, 291.47 s; host load average 4.59 at start of the warm run and
  2.81 right after the sample; none of this session's builds or tests ran
  during it (other sessions on the host may have).
- Checksums of every warm-before stdout, stderr and status file are in
  `$E/reports/warm-before/SHA256SUMS` (`sha256sum -c` from that directory).
- Small CLI fixture: `$E/sample/repo` holds the sources of
  `annotated_and_defaulted_required_member_aliases_in_both_reports` plus
  `computed.js`, committed on `main`, then `api.js` edited `return 1` →
  `return 2`. `python3 -I $E/scripts/sample.py $E run <label>` runs
  `blast-radius --depth 2` with `--json`, `--jsonl`, `--plain` and
  `--json refs read`, each cold (fresh database), warm, and `--no-cache`;
  baseline outputs are in `$E/sample/out/before/`. All three runs of each
  mode are byte-identical. The predecessor reports: `keyed.js` and
  `typed.ts` resolved via `parse`; `computed.js` `pick` name_only
  `unsupported_form`; `fallback.js` `parse` name_only `unsupported_form`;
  `lazy.js` `parse` name_only `dynamic_import`, which confirms the planning
  probe.

### Gates

- Scope calculator over the whole uncommitted tree
  (`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`):
  `packages` = claudine, claudine-cli, darkmatter, darkmatter-cli,
  darkmatter-lsp, simplified-schema, test-toolkit; `change_class` =
  `package`. Those packages come from the 117 uncommitted entries that
  predate this session, not from this phase. This phase's own files (plan,
  log) alone give `packages: []`, `change_class: documentation`. Because the
  full-tree output is non-empty, the gates were run for the tree-hugger area.

- `just test --no-fail-fast` (tree-hugger): 7,218 tests run, 7,218 passed,
  0 skipped; tree-hugger 4,238 and tree-hugger-cli 2,980; no test at or above
  5 s. `just lint` (tree-hugger): exit 0. Logs in `$E/logs/phase1-just-*.log`.

### Test scope and OS

- No production code or test changed in this phase, so there is no
  requirement-to-test mapping and no new targeted test; the phase's
  "behavior" is the frozen evidence itself, checked by the byte-identity of
  the prime and warm runs and of the sample's cold, warm and `--no-cache`
  runs.
- Bracket 1 (`hug blast-radius` over changed symbols) has no changed
  symbols; bracket 2 is the full tree-hugger run above; bracket 3 was
  skipped because no exported signature, type or output changed (no source
  edit at all).
- Cross-OS check: not needed. The phase adds no `#[cfg]` or OS-specific
  code and changes no path handling, file-system access or process spawning
  in any package; it was left to the final phase.
