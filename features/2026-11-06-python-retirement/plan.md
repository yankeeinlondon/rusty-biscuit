---
kind: plan
name: python-retirement
spec: 2026-11-06-python-retirement
total_phases: 6
created: 2026-11-12
phase: 1
agent: claude/sonnet
yolo: true
---

# Plan: retire Python from repository automation

## Summary and Definition of Done

### What the work is

`git ls-files '*.py'` finds about 210 Python files. About 140 of them are
maintained automation (roughly 21,000 lines of source and 34,000 lines of
tests under `scripts/`, plus `tools/test-toolkit/tests/fixtures/release_path/driver.py`
and `scripts/ci/fixtures/pre-push/affected_scope_stub.py`); the rest are
inert fixtures (`tree-hugger/lib/tests/**`) or historical analysis scripts
under `features/`, `fixes/`, `reviews/` and `docs/research`, which are out of
scope. Python is also launched from places that are not `.py` files: 11
workflows and 3 composite actions (`python3 scripts/ci/...`, `"${PYTHON}"`,
`PYTHONUTF8`), `justfile` and `just/*.just` (`python3 scripts/...`, `python3 -`
heredocs, `#!/usr/bin/env python3` recipes, `BISCUIT_CI_PYTHON`),
`scripts/*.sh` (`ensure-ci-tools.sh` provisions Python, `kache-host.sh`
embeds six Python programs, `distribution/pinned-python.sh`), `scripts/init.ps1`,
the Rust launcher `scripts/ci-push/python.rs` (interpreter selection) and its
tests, `tools/evidence-store/cli/capture-parity.ts` (spawns `python3 -I`),
`prompts/dependency-upgrade.md` (runs `collect.py`), `sniff/justfile`,
`.github/distribution/build-images.json` (installs `python3` into build images),
and `evidence-client/justfile`'s `fixtures-check` recipe (runs the three corpus
generators under `evidence-client/tests/fixtures/`, R15). Two modules arrived
after this plan was first written and are covered by name: the permission-report
helper `scripts/ci/permission_scope.py` (R19) and those `evidence-client`
generators.

The work ports every one of those that is still needed to Rust inside the
existing `repo-deps` package (`scripts/`), switches every caller in the same
change, deletes the Python and its tests, deletes the interpreter plumbing, and
adds a Rust contract check so executable Python cannot return.

### Definition of done

1. `git ls-files '*.py'` lists nothing under the maintained surfaces (Rule 14);
   the only `.py` files left are inert fixtures and historical analysis scripts
   that the guard's documented exception list names.
2. The Rust guard (`tools/test-toolkit/tests/no_python_automation.rs`) passes on
   the tree and fails on each representative forbidden form in its small fixtures.
3. A smoke run of every representative command in Phase 6 succeeds with every
   Python launcher removed from `PATH` (`python`, `python3`, `python3.*`, `py`,
   `py.exe`, `uv`, `pip`); `just`, `bash`, `cargo`, `git`, `gh`, `jq`, `node`
   stay available.
4. The ledger in `implementation-log.md` lists every maintained Python entry
   point with callers, tests, disposition and Rust owner, and has no row
   without a verified replacement or justified removal.
5. `just test repo-deps`, `just test test-toolkit`, `just lint` in `scripts/`
   and in `tools/test-toolkit/`, and `just ci-local --plan` run clean; any
   required evidence that is unavailable on the host is recorded as unavailable,
   never as passed.
6. `scripts/Cargo.toml` `companion-suites` lists no `.py` suite and no
   `SUITE_REGISTRY` entry claims one; non-Cargo suites that remain (TypeScript,
   `artifact-publisher`) keep their individual outcomes and `counts: null` where
   they report none.
7. `docs/`, READMEs, `docs/dependencies.md`, `.claude/skills/{os,rust-devops,rust-testing,just}`
   and `CLAUDE.md` describe the Rust entry points, bootstrap, recovery and the guard;
   no setup or troubleshooting text tells a developer to install Python.

### Execution conventions (apply to every phase and every sub-agent)

- The whole session tree is **non-interactive**: no prompts, no `ssh-add`, no
  `sudo`, no interpreter REPLs. State this in every sub-agent brief.
- Stay in the session's worktree and branch; never create another. Never commit,
  push, run `cargo fmt`, or move the feature to `_completed`. Record progress,
  verification and departures in `features/2026-11-06-python-retirement/implementation-log.md`.
- Load the `rust-testing`, `rust-devops` and `os` skills before the first test or
  CI-contract edit. Use `just test <pkg>` / `just lint`; never `cargo test`.
- A test must never publish a release, upload production assets, or touch a
  Homebrew tap; every write path is tested against temporary directories and fakes.
- While a Python module is still the live implementation, do **not** change its
  behavior except to delete it. Each port task captures its goldens first (Rule 9).

## Phase 1: Account for every execution path

Goal: a complete, mechanical inventory and ownership map, every open choice
settled, prerequisite state recorded. No code changes outside
`features/2026-11-06-python-retirement/` except the one `biscuit-hash` task.

### Necessary Rules

**R1. Ruling `lost-runner-identity` is Option 1.** Both name readers move to
Rust unchanged in meaning: `runner_loss.py` lost-runner attribution and the
coverage-audit job discovery of `reuse_validation.py::AUDIT_JOB`. They parse only
the stored matrix values in the job display name, keep every historical name
form the Python recognizes, validate each parsed `{package, environment, gate}`
against the resolved plan, and leave a job whose name does not parse or does not
match a planned cell *unverified* (reported, never attributed). No new name
reader, no dispatch change, no job-to-cell store. Evidence: spec ruling
`lost-runner-identity` (2026-11-12); `.github/workflows/_area-ci.yml` header
and `_package-ci.yml` lines 147–150 (`GATE_SEGMENT`). If the rust-evidence-client
port already moved `AUDIT_JOB` to Rust (its plan rule 14), the Rust copy stays
the single reader and `runner_loss` calls it; no second copy is written. The
rename-coupling consequence is covered by a compatibility test over frozen
historical names (R9).

**R2. Owner: the existing `repo-deps` package; no new package, no merge of
`ci-rollup`.** Evidence: spec "Use the existing repo-deps package"; the
`scripts/*.rs` tools (`ci-rollup`, `ci-plan`, `ci-build`, `drift`, `slow-tests`,
`feature-attribution`, `ci-push`) already live in that one package, so the
"merge into the same structure" has nothing left to merge. `ci-rollup` stays a
separate no-feature bin because merging it would force the planner's gix/duckdb
closure onto the merge gate, which `scripts/Cargo.toml` forbids. Record this in
the log. The feature levels are unchanged in meaning: `ci-rollup` links no
monorepo crate; `build-tools` stays lighter than `local-tools`.

**R3. New executables (final names, owner level, contents).** Evidence for the
level split: `scripts/Cargo.toml` header (Cargo compiles the union of enabled
dependencies, so each bin sits at the lowest level it can).

| Bin | Level (`required-features`) | Replaces |
|---|---|---|
| `dev-edit` | none (std, `serde_json`, `toml`, `anyhow` only) | `kache-config-merge.py`; the six `python3` programs in `scripts/kache-host.sh`; the `python3 -` / `python3 -c` bodies in `justfile` (toolchain pin at line ~377, kache daemon JSON at ~1207) and `sniff/justfile:235` (`target_directory`) |
| `shipped-schemas` | none | `scripts/shipped_schemas.py` |
| `ci-cell` | `build-tools` | in-cell producers: `cell_contract.py`, `completion.py`, `build_status.py`, `storage_sample.py`, `companion_suites.py`, `suite_runner.py`, `hosted_observations.py emit` |
| `ci-run` | `build-tools` | workflow-level decisions: `runner_loss.py`, `publish_gaps.py`, `reuse_validation.py` (what remains after rust-evidence-client), `diff_scope.py`, `integration_release.py`, `workflow_reading.py`, `hosted_observations.py publish/recover`, `post_merge*.py`, `schema.py` CLI (`contract`) |
| `release-ops` | `local-tools` (needs gix for tag/ancestry reads) | `release_path.py`, `distribution.py`, `scripts/distribution/{installers,inspect_archive,native_notices,tap,verify_binstall,verify_runtime,run_suites}.py` |
| `repo-ops` | `local-tools` | `seed.py`, `constraints.py`, `consolidation.py`, `evidence_index.py`, `scripts/dependency-report/collect.py`, `_status_recent` recipe body in `just/devops.just:2965`, the `ci-local` interpreter plumbing in `just/ci-local.just` |

A Python module not named above that the Phase 1 inventory finds (for example a
module a prerequisite added, such as `post_merge.py`, `post_merge_report.py`,
`evidence_client.py`) gets this disposition: `evidence_client.py` is deleted
(its callers call the `evidence-client` binary or crate directly, per the
rust-evidence-client plan rule 15, whose adapter exists only to be retired
here); every other module is ported into the bin of the same level as its
callers: workflow-time → `ci-run`, in-cell → `ci-cell`, local → `repo-ops`.
The one exception is `permission_scope.py`, which runs from the base commit's
checkout and has its own rule (R19).

**R4. Module layout.** Library modules follow `ci-push`'s `#[path]` pattern in
`scripts/lib.rs`, each gated by its feature: `ci_tools` (`build-tools`,
directory `scripts/ci-tools/`, submodules `args`, `json`, `gh`, `schema`,
`cell_contract`, `completion`, `build_status`, `storage_sample`, `companions`,
`runner_loss`, `publish_gaps`, `reuse`, `diff_scope`, `workflow_reading`,
`integration_release`, `observations`, `post_merge`), `release_ops`
(`local-tools`, `scripts/release-ops/`), `repo_ops` (`local-tools`,
`scripts/repo-ops/`). `dev-edit` and `shipped-schemas` are self-contained bin
files with `#[path]` test modules (`dev-edit-tests.rs`, `shipped-schemas-tests.rs`),
the same shape as `ci-rollup`, because `lib.rs` compiles empty without features.
Each bin file is argument forwarding only: `fn main` parses argv and calls
`ci_tools::<module>::run`. Decisions are tested through `run`-style public
functions (the `ci_push::run` pattern), not by spawning the binary per case.

**R5. Argument parsing is hand-rolled**, through one shared `ci_tools::args`
helper (long flags, `--flag value`, `--flag=value`, repeated flags, `--help`
text). Evidence: no `clap` in `scripts/Cargo.toml`; `ci-rollup`, `ci-plan` and
`ci-build` hand-parse; Cargo compiles the union of enabled dependencies, so
`clap` would add to `ci-build`, which sits on every scope calculation's path.
Each ported entry point keeps its Python flag names, positional arguments and
exit statuses exactly (Rule 9 records them first).

**R6. Output discipline.** Machine-readable output goes to stdout (or the
`--out`/`--output` file) exactly as the Python did; diagnostics go to stderr.
Human-facing terminal output (only `repo-ops` `status-recent`, `dependency-report`
summary links, and the help text) uses `biscuit-terminal` components. Documents
that Python emitted with `json.dumps(..., indent=2)` are emitted from typed
structs with declared field order and a trailing newline; open-ended passthrough
values use `serde_json::Value`. Parity is **semantic** (spec Phase 2), except for
documents that are hashed or compared byte-for-byte: those use the existing
canonical serialization (sorted keys, same number formatting) in
`evidence-client::canonical` / `ci-planner` — do not write a third canonicalizer.

**R7. No second reader of plans, evidence or hashes.** Resolved-plan types and the
validator come from the `ci-planner` library (`plan` module); evidence documents
(receipts, observations, completion records, manifests) from `evidence-client`.
Both are optional dependencies of `repo-deps` enabled by `build-tools` with
`default-features = false`. Phase 2 Task 2.1 makes the `plan` (resp. contracts)
surface compile without gix, sniff, duckdb or `cargo_metadata` and adds a test
that `cargo tree -p repo-deps --no-default-features --features build-tools -e normal`
contains none of `gix`, `duckdb`, `sniff`. Hashing uses `biscuit-hash` only
(`xx_hash` for identities, `blake3`, and `sha256` for the distribution checksums
Python computed with `hashlib.sha256`). Discovery uses `sniff`; repository reads use
`gix` (remote transport — `ls-remote`, `fetch`, `push` — stays on the Git CLI, as
`scripts/Cargo.toml` already documents). `gh` stays an external supported tool
called through a `Gh` trait (real implementation shells out to the `gh` binary
named by `BISCUIT_GH_BIN`, default `gh`; tests inject a fake), because the Python
used `gh api` and no in-process GitHub client exists in the workspace.

**R8. Bootstrap (how each executable is obtained before first use).**
One launcher, `scripts/ci/tool.sh <bin> [args...]` (Bash; every workflow step
already uses `shell: bash` or `wsl-bash`; `just` recipes call it too). It runs, in
order: (1) `$BISCUIT_CI_TOOLS_DIR/<bin>[.exe]` when that directory is set and the
file exists; otherwise (2) `cargo run --quiet --locked -p repo-deps --no-default-features --features <level> --bin <bin> -- args`, with `<level>` taken from a table inside
the script that mirrors R3. A failed build or a missing `cargo` exits **127** with
`tool.sh: cannot obtain <bin>: <reason>` and never falls back to anything else.
Per environment:
- fresh developer checkout: `just init` already requires the Rust toolchain; `cargo run` builds on first use; `just init` additionally builds `dev-edit` first (it needs it before kache exists) with `cargo build --locked -p repo-deps --no-default-features --bin dev-edit`.
- hosted Linux/macOS/Windows cells: the step that already installs the toolchain is followed by one step `cargo build --release --locked -p repo-deps --no-default-features --features build-tools --bin ci-cell --bin ci-run` writing to `$RUNNER_TEMP/ci-tools` and exporting `BISCUIT_CI_TOOLS_DIR`; Windows uses `.exe` and the MSYS path conversion `cygpath -u` for `BISCUIT_CI_TOOLS_DIR`.
- the planner is never needed to build these helpers (they do not read a plan to compile).
- **WSL2 guest** (no compiler there): `ci-cell` is built for Linux by the producer exactly as the Linux `ci-build` already is and shipped **inside the CI build archive beside `ci-build`**, using the same mechanism (`scripts/ci-build-archive.rs`, the `key_helper` verification output in `_wsl-ci.yml`/`_package-ci.yml`); the verification step gains a sibling output `cell_helper` (the verified path to the archive's `ci-cell`). The guest's "Verify all expected results reported" step then runs `ci-cell completion` from that path, guest-local, over guest-local reports; the Windows executable and a host-side check cannot substitute. The guest package list loses `python3` (the `apt-get install` line and `python3 --version` in `_wsl-ci.yml`).
Evidence: `_wsl-ci.yml` lines 297–317 and 887–902 (guest has no Cargo; ruling R2 provisioned `python3` only because of `completion.py`), `scripts/ci-build-archive.rs`, `.github/ci/README.md` line 979.

**R9. Contract capture before replacement (every port task).** Before changing a
module, the task writes frozen cases to `scripts/fixtures/python-golden/<module>/<case>.json`:
`{args, stdin, env (only the variables the program reads), files_before, exit, stdout, stderr_kind, files_after, network_calls}`;
generated by running the **Python in place against temporary directories and fake
services** (fake `gh` script on `PATH`, temp `$HOME`, `--root` temp trees), never against production
state. Normalize only temporary roots, run IDs it generated, and timestamps it took from the clock. Cases cover the
success path, every error exit, malformed input, and the module-specific list in
the task. A one-time generator lives in the task's commit as a Rust test helper that
shells out to the Python **only while the golden is being captured**, recorded
in the log, and is deleted with the module in Phase 5 (the guard would reject it
afterwards). The Rust tests read the goldens as data (spelled in the forms the
`rust-testing` skill lists for repository reads; see `docs/cicd/test-inputs.md`).

**R10. Input robustness: default outcome and exceptions.** Default: every
invalid field or document shape produces a located error (field path and, for
JSONL/TOML, line), exit status 2 where Python used 2 (otherwise the Python's
status), runs nothing, publishes nothing, writes nothing. Exceptions are exactly
the cases the Python accepted, recorded per validator in the golden (for example
"absent `retry_of` is valid", "`counts: null` is a recorded no-count"). Loaders in
play and what each loader's tests cover once:
- *strict JSON loader* (`ci_tools::json::load`): used by plans, reports, manifests, completion records, selections. Python used `json.loads`, which accepts duplicate keys (last wins), `NaN`/`Infinity`, and ignores nothing after the value (`Extra data` is an error). The Rust loader keeps duplicate-key last-wins and **rejects** trailing content and non-finite numbers *only where the Python module rejected them in its golden*; otherwise it behaves as `serde_json`. Test once: duplicate key, trailing garbage, `NaN`, BOM, null/scalar root.
- *JSONL loader* (producer manifests, JUnit-adjacent logs): per-record via the JSON loader; blank line behavior as Python's goldens show. Test once.
- *TOML loader* (`dev-edit kache-config-merge`, `Cargo.toml`, `deployment.yaml` is YAML — read by the existing `biscuit-file` `Yaml`, never a new parser): `toml` crate; document shapes: duplicate key, trailing invalid content, a header-like line inside a multi-line string (the Python documents that its line scan is confused by it; the Rust keeps the line-oriented merge and relies on the post-merge `toml` parse gate, with a golden proving the original is untouched on failure).
- *Field validators*: `ci_tools::schema` validators are shared by `cell_contract`, `completion`, `reuse`, `runner_loss`, `publish_gaps`, `observations`. Walk absent / explicit null / wrong type (whole, one element, every element) / empty **once per shared validator** in `ci_tools::schema` tests (the golden of `test_schema.py` already enumerates them); each consuming module then has a control case and one invalid shape proving it is wired to that validator. Optional-with-null distinctions use `Option<Option<T>>` or a `present` deserializer; never `#[serde(default)]` on a load-bearing field.
- Spawn the binary only to prove wiring: per bin, one control invocation and one invalid-input invocation asserting stderr location, exit status, and no output file.
- Smell grep before a port task is done (record the output in the log; each hit is rewritten or justified in a code comment): `git grep -n -E 'serde\(default|filter_map\(.*as_str|unwrap_or_default\(|\.ok\(\)' -- scripts/ci-tools scripts/release-ops scripts/repo-ops scripts/dev-edit.rs`.

**R11. Release and distribution behavior is preserved, not redesigned.** The port
keeps every mode of `release_path.py`, `distribution.py` and `tap.py`: approval and
rollout checks, immutable-upload checks, credential separation (one credential per
step, as the workflows grant today), and the split between verification and
publication modes (`distribution.py publish` still refuses a verification
selection). The Rust code defaults to non-publishing: every command that
writes outside a temp/output directory takes the target (`--repo`, `--tap-dir`, `--api-base`) as
an argument or `BISCUIT_*` variable, and tests point them at temp directories and fake services. Where
`2026-10-27-release-process` replaced `release-pr`/`select prepare` with `release`
and `release-guard` commands, the Python subcommands it removed are recorded as
"replaced by prerequisite" and **not** ported; whatever `release_path.py` subcommand
is still referenced by `release-plz.yml` after that feature (the publish path:
`select publish`, `inventory`, `publish`, `diagnose`, `update`, `calculation-report`)
is ported. Python `-I`-flag calls (`python3 -I scripts/ci/release_path.py update`) used
by the `release` crate's `propose` become `release-ops release-path update`; that call
site is in the `release` package and is edited in task 3.5.

**R12. `schema.py` ports whole, minus the planning half.** `ci-planner` owns the
resolved-plan model (its rule 8). What remains — receipts, certifications, build
status, completion, producer manifests, companion records, schema registry and the
`.github/ci/schemas/contract.json` generator — becomes `ci_tools::schema`. `python3 scripts/ci/schema.py`
(regenerate `contract.json`) becomes `ci-run schema-contract --write` and
`--check`; `just` recipes and the `Rust accepted-record` tests in
`tools/test-toolkit/src/archive_guard.rs` (which mirror `schema.py` constants, e.g.
`ARCHIVE_GUARD_FIELDS`, lines 228/238/389/520/1961) then read the Rust constants
through the `contract.json` file only; the comments naming `schema.py` are
rewritten to name `ci_tools::schema`. No persisted format changes; no version bump
(spec). `docs/cicd/schema-versions.md` is edited only to say the validators are in
Rust.

**R13. Companion suites.** Every `.py` entry in `scripts/Cargo.toml`
`[package.metadata.ci.tests].companion-suites` is removed when its tests become Rust
tests counted by nextest (all of them: `test_affected_scope.py`, `test_build_key.py`
and `test_inputs.py` are deleted by the planner prerequisite; `test_build_status.py`,
`test_ci_local.py`, `test_completion.py`, `test_constraints.py`, `test_cross_check.py`,
`test_evidence_reuse.py`, `test_hosted_observations.py`, `test_local_evidence.py`,
`test_publish_gaps.py`, `test_resolved_plan.py`, `test_reuse_validation.py`,
`test_runner_loss.py`, `test_schema.py`, `test_seed.py`, `test_storage_sample.py`
port to Rust unit/integration tests in the owning module). `artifact-publisher`
(Node, `scripts/ci/artifacts`) stays as the only non-Cargo companion of `repo-deps`.
`distribution` (the `scripts/distribution/run_suites.py` suite) is removed: its
tests (`test_{inspect,installers,licenses,tap,verify_binstall,verify_runtime}.py` and
`scripts/ci/test_distribution.py`) become Rust tests in `release_ops`.
`.github/ci/suite-registry.json` (created by the planner prerequisite) loses the
removed entries; `companion_suites` itself becomes `ci_tools::companions` reading
that JSON (the planner's rule 16 duplicate lookup is deleted here, and logged).
`tools/test-toolkit/Cargo.toml` source-inputs (lines ~96–114 list `kache-config-merge.py`, `shipped_schemas.py`,
`release_path.py`, `integration_release.py`, `distribution.py`, `installers.py`, `pinned-python.sh`,
`tap.py`, `verify_binstall.py`) is rewritten to the new Rust sources and the `scripts/Cargo.toml`
`source-inputs` for packages that read them is updated in the same change.

**R14. The guard: location, surfaces, forms, exceptions.**
- Location: `tools/test-toolkit/src/no_python.rs` (scanner, pure function `scan(root, &Surfaces) -> Vec<Violation>`) and `tools/test-toolkit/tests/no_python_automation.rs` (tests); small fixtures under `tools/test-toolkit/tests/fixtures/no_python/{forbidden,clean}/`. It is part of the existing `test-toolkit` L1 suite, not a CI job, and needs no interpreter. Register the test file the way its siblings (`kache_config_merge_contracts.rs`) are registered.
- Surfaces (the list of tracked paths, from `git ls-files` through `sniff`'s repository API, matched by glob): `.github/**`, `.githooks/**`, `justfile`, `**/justfile`, `just/**`, `scripts/**`, `tools/**` (excluding `tools/**/node_modules/**` and `tools/test-toolkit/tests/fixtures/no_python/**`), `prompts/**`, `darkmatter/prompts/**`, `claudine/prompts/**`, `.claude/settings*.json`, and the Rust launcher/test surfaces the inventory identified: `scripts/**/*.rs`, `tools/test-toolkit/**/*.rs`. The other forms are checked only there; `sniff/`, `tree-hugger/`, `claudine/` sources and docs may say "Python".
- The tracked-`*.py` form is checked over the **whole tree**, not only the surfaces, so a package area cannot add a Python program the surfaces do not reach (as `evidence-client/tests/fixtures/` did). Excluded: the historical-record directories `features/**`, `fixes/**`, `reviews/**` and `docs/research/**` at the root and inside any package area (`*/features/**` and so on), and the inert grammar inputs under `tree-hugger/lib/tests/**`. A `.py` file anywhere else fails unless `exceptions.toml` names it.
- Forms rejected: a tracked `*.py` file in a surface; a shebang naming `python`, `python3`, `python3.N`, or `env python…`; a command-position `python`, `python3`, `python3.N`, `py` (alone or `py -3`), `uv run`, `pip`/`pip3`/`pipx`; `python -c`, `python -m`, `python -I`, `python - <<`; here-document terminators `PY`/`PYTHON` opened after a python command; `actions/setup-python`; `PYTHONUTF8`/`PYTHONPATH`/`PYTHONIOENCODING`; the variables `PYTHON`, `BISCUIT_CI_PYTHON`, `BISCUIT_CI_PYTHON_ARGS_FILE`; a path ending `.py` that is not inside a quoted prose sentence in `*.md`; in `*.rs` a string literal `"python"`, `"python3"`, `"py"` or ending `.py` passed to `Command::new`/`.arg`/`which`; in `*.ts`/`*.cjs` a `spawn*`/`exec*` call whose first argument is one of those literals. "Command position" = first token of a shell line or after `&&`, `||`, `|`, `;`, `$(`, backtick, `then`, `do`, `exec`, or `sudo`.
- Rejected too: an apt/brew/dnf package install of an interpreter (it provisions Python). Not rejected: the bare word "Python" in prose, language-support code, program-detection lists, examples, and inert fixture data outside the surfaces.
- Exceptions: one file `tools/test-toolkit/tests/fixtures/no_python/exceptions.toml`, entries `{path, form, reason}`; a path-and-form pair, never a directory glob over tests. An exception whose path no longer matches fails the test (stale exception). Phase 5 populates it only with entries that survive review of every hit; expected: none.
- Fixtures cover: a `.py` file, a `.py` file in a package area's `tests/fixtures/` outside the surfaces, the same file under a package area's `features/` (clean twin), a shebang, a workflow `run:` line, a `just` recipe line, a `python3 - <<'PY'` heredoc, a `"${PYTHON}"` call, an indirect launch through `$PYTHON`, `uv run`, a Windows `py -3`, a Rust `Command::new("python3")`, a TS `spawnSync("python3", …)`, a `.cjs` `execFileSync("python", …)`, and clean twins (prose "Python", a quoted `grep python` pattern in a comment-only line).

**R15. What is removed outright (no Rust replacement).**
`scripts/distribution/pinned-python.sh` and the `PYTHON`/`requirements-distribution.txt` venv in `.github/actions/setup-dist/action.yml` (the action's `python3 -`
pin-reader at line 49 becomes `ci-run`/`release-ops` subcommand `distribution-pins` reading the same file; the venv and `pip install` step disappear);
`scripts/ci/requirements-distribution.txt`; `scripts/ci-push/python.rs` and `PythonCommand`, `BISCUIT_CI_PYTHON`,
`BISCUIT_CI_PYTHON_ARGS_FILE`, the `python=(…)` selector block and the `python3 is required` guard in `just/ci-local.just` (lines ~107–210) and their tests
(`scripts/ci-push/tests/python.rs`, `scripts/ci-push/integration/python.rs`, the python-stub parts of `launcher.rs`, `parity.rs`, `push.rs`, `evidence_fixture.rs`, `orchestration.rs`);
`ensure_python`/`activate_windows_python` in `scripts/ensure-ci-tools.sh` (and its final `python3 -c` assertion at line 215);
the Python block in `scripts/init.ps1` (lines 36–41); `PYTHONUTF8` in `_package-ci.yml` and `_wsl-ci.yml`;
the `python3` apt package in `.github/distribution/build-images.json` line 47;
`tools/evidence-store/cli/capture-parity.ts`'s Python execution and the `python`-gated
leg of `tools/evidence-store/tests/node/parity-fixtures.test.ts` (the frozen parity fixtures under
`tools/evidence-store/tests/fixtures/parity/` stay as data and the self-consistency tests stay; `capture-parity.ts` is deleted, and the
`contracts-parity.test.ts` expectations that name "the Python contract" are reworded to "the frozen contract");
`tools/test-toolkit/tests/fixtures/release_path/driver.py` and the release-path tests that drive it (replaced by Rust tests of `release_ops::release_path`);
`scripts/ci/fixtures/pre-push/affected_scope_stub.py` (the hook tests stub the Rust planner instead);
the `evidence-client` corpus generators `evidence-client/tests/fixtures/{capture_parity,parity_program}.py` and
`evidence-client/tests/fixtures/qualification/capture.py` with the `fixtures-check` recipe in `evidence-client/justfile`
(they import `scripts/ci/*.py` and cannot run once it is gone; the frozen `parity/` and `qualification/` data stay, and
the `generator` field in their manifests stays as a record of how they were made, so `fixture_corpora.rs` keeps
asserting it; `evidence-client/docs/fixtures.md` and `tests/fixtures/qualification/README.md` are rewritten to say
the corpora are frozen and can no longer be regenerated, and drop the regenerate/check commands and the "Checking for
drift" section);
`scripts/ci/__pycache__` and `scripts/distribution/__pycache__` if tracked (`git ls-files` decides; delete tracked ones).
`scripts/cross-check*.sh` keep their logic but call `tool.sh` instead of `python3`; its
host-side comment "the native Windows rig has no usable `python3`" is deleted.

**R16. Prerequisite state is recorded, not waited on.** The three `depends-on`
specs and their chain (`rust-evidence-client`, `merge-triggered-os-runs`,
`any-host-evidence`) have `implemented: false` at planning time. This plan runs after
they are implemented. Task 1.1 records, per prerequisite, whether its Rust crate
(`ci-planner/`, `evidence-client/`, `release/`, `os-failure-reports/`) exists, in the log. The inventory
(Task 1.2) lists whatever `.py` files exist at that moment; the dispositions in R3 are keyed by **module**, so a module a
prerequisite already deleted is recorded "replaced by prerequisite: <spec>" and a module still present is ported to its R3 owner. If `ci-planner` or
`evidence-client` is absent from the workspace, Phase 1 ends in failure with message
`prerequisite missing: <crate>` in the log (this plan does not reimplement either); this is the only stop condition in the plan.

**R17. WSL2/Windows/macOS facts.** Hosted Windows steps run Bash (Git Bash/MSYS): the launcher is Bash, executables get `.exe`, paths passed to native programs go through `cygpath -m`, and `\r\n` is normalized when reading text the Rust code did not write. `kache-host.sh` already documents that a Windows `python3` wrote `\r\n` and needed `tr -d '\r'`; the Rust `dev-edit` writes `\n` only and the shell wrapper stops piping through `tr`. Load the `os` skill for the specifics and, per its rule, add any new OS fact learned to that skill in the same change.

**R18. No performance spike.** The spec asks for none, and the planner prerequisite owns startup cost. Decision: no benchmark and no wider measurement is included; startup of `ci-cell` is measured nowhere in this plan. No other spike is needed: every question the spec leaves open is a code-reading question answered above.

**R19. The permission report runs the base commit's code, so its port has its own
shape and a known one-time cost.** `scripts/ci/permission_scope.py` (320 lines,
tests `test_permission_scope.py`, 293) backs `ci.yml`'s `permission-scope` job
("Report permission changes"). That job is a trust boundary: it checks out the
**base** commit under `$RUNNER_TEMP/permissions-trusted` and runs only that
checkout's code, fetching the candidate as Git objects that are never built or
run (`ci.yml` job header). It has two subcommands, ported differently:
- `scope` is the cheap path check every pull request and push pays before any
  toolchain is set up. It becomes the Bash script `scripts/ci/permission-scope.sh`
  (`git` and `jq` only), not a `ci-run` subcommand, because a Rust tool here
  would add a `repo-deps` build to every pull request's job and gain nothing:
  the logic is a `git diff --name-only -z` against the path lists in
  `.github/ci/permission-inputs.json` (an entry ending in `/` matches by prefix),
  a `git ls-tree` walk that treats a committed symbolic link in a policy file's
  path as "reads beyond itself", and the `REFERENCE_LINE` test on the blob. Same
  flags, same `decision=`/`reason=` lines, same `uncompared` cases (no base,
  base has no checker), exit 1 on malformed inputs or a non-40-character id.
  It runs only on `ubuntu-latest`.
- `decide` (turns the checker's JSON report into `permission_change=…` on
  stdout, the summary on stderr, and the template data at
  `$PERMISSION_REPORT_DATA`) moves into the trusted checker that the job already
  compiles, `darkmatter/lib/examples/permission_widening.rs`, as a `--decide
  --report FILE --status N` mode with the same outputs and the same refusals
  (failed checker, report not JSON, inconsistent `potential_widening`/`reasons`,
  no `policies`). The decision logic is a function the example calls, tested as
  darkmatter L1 tests, so it adds no second compile to the job. The value
  encoding (`literal`, `code`) must stay byte-identical, since Darkmatter
  renders the data verbatim into `.github/ci/permission-report.md`.
- Goldens (R9) for both, from `test_permission_scope.py`'s cases: every
  `decision` and `permission_change` value, the bootstrap and no-base cases,
  a policy file that is a symbolic link, a `permissions:` reference, and each
  `decide` refusal. `scope` is tested by a test-toolkit L1 test that runs the
  script against temporary Git repositories; `decide` by darkmatter L1 tests.
- **The one-time cost.** The job always runs the *base* commit's helper, and the
  workflow that names it comes from the candidate. So in the change that
  switches `ci.yml` to `permission-scope.sh` and deletes the Python, the base
  has only the Python, the new step finds no helper, and the job reports
  `uncompared` ("the base commit has no trusted checker (bootstrap)"); every
  later pull request compares normally. Taking that cost once is the decision.
  Running both helpers for a while would need a Python fallback in `ci.yml`,
  which the guard forbids, and splitting the cutover into two merges is out of
  proportion for a report that never gates. To keep the uncompared run from
  hiding anything, the change that lands this plan **must not modify any
  `policy-files` or `default-schemas` entry** of `permission-inputs.json`
  (`.darkmatter.yaml`, `.claudine/config.yaml`, the two default schemas); a
  test-toolkit test asserts the branch's diff touches none of them, and the
  log records the expected `uncompared` result.
- `permission-inputs.json` `checker-inputs` replaces
  `scripts/ci/permission_scope.py` with `scripts/ci/permission-scope.sh` (the
  example is already listed); `permission-report.md`'s header comment names the
  example's `--decide` mode instead of the script. The planner prerequisite's
  copy of the companion list (`affected_scope.py`, `"test_permission_scope.py"`)
  loses that entry if it still exists.

### Wave 1 (Phase 1; tasks 1.1 and 1.2 run concurrently, 1.3 after both)

- [ ] **1.1 Prerequisite state** — record R16.
    - For each of `ci-planner/`, `evidence-client/`, `release/`, `os-failure-reports/`, `.github/ci/suite-registry.json`, `.github/workflows/post-merge.yml`: `ls`/`test -e`, record present/absent and the commit that introduced it, in the log. If `ci-planner` or `evidence-client` is absent, write `prerequisite missing: <crate>` as the first log line and stop the plan.
    - Run `cargo metadata --no-deps --format-version 1 | jq -r '.packages[].name'` and record whether the packages exist.
    - Check `biscuit-hash` for the `sha256` feature (`rg -n sha256 biscuit-hash/lib/Cargo.toml`). If absent, add it exactly per the rust-evidence-client plan rule 5: optional `sha256` feature, public functions hashing bytes and `Read` that return lowercase hex, default features unchanged, a test with two known vectors (`""` and `"abc"`), update `biscuit-hash` README/skill/`docs/dependencies.md`.
- [ ] **1.2 Mechanical inventory** — produce the ledger.
    - Write `features/2026-11-06-python-retirement/inventory.md` (linked from the log) with one row per maintained entry point: path, subcommand/mode, callers (file:line), tests, disposition (`replaced by prerequisite: <spec>` | `removed (R15)` | `ported: <bin> <module>`), Rust owner, status column (`todo`).
    - The row set comes from three commands, all recorded verbatim in the log so a later reader can rerun them: `git ls-files '*.py' | rg -v '^(tree-hugger/|.*features/|.*fixes/|.*reviews/|claudine/docs/research|messenger/features)'`; `git ls-files -z | xargs -0 rg -n -I -e '(^|[^A-Za-z_/.-])(python3?|py -3|PYTHONUTF8|setup-python|pinned-python|uv run)([^A-Za-z_]|$)' -e '\.py\b' -- .github just justfile '**/justfile' scripts tools prompts darkmatter/prompts claudine/prompts .githooks .claude/settings.json sniff/justfile`; and, for imports and subprocesses, `rg -n 'import |subprocess|sys\.executable|os\.system' <each py file>`.
    - Follow indirection: `just/*.just` recipes that call `scripts/ci/*.py` through `${python[@]}` / `$PYTHON`; Rust launchers (`scripts/ci-push/*.rs`, `scripts/ci-build-*.rs`, `scripts/ci-rollup*.rs`, `scripts/ci-change-inventory.rs`, `tools/test-toolkit/**`) via `rg -n '"python3?"|\.py"|PythonCommand'`; claudine `compose --dry-run` execution of `prompts/dependency-upgrade.md:45`.
    - The starting rows (from the spec table and this plan's read) are pre-filled by R3/R15; the commands add any row not listed. Add a "Not in scope" block listing the excluded `.py` paths so the guard exceptions are traceable.
- [ ] **1.3 Contract sheets** — after 1.1 and 1.2.
    - For each `ported` row, add to the inventory a contract sheet: arguments, output fields, exit statuses, env inputs, filesystem and network effects, error cases. Source: the Python's `argparse` definitions, docstring "Exit status" sections (`companion_suites.py` shows the convention), and callers. Mark behavior a prerequisite supersedes as `superseded: <spec>` and do not port it.
    - Checkpoint (Phase 1 gate): every `.py` and every non-`.py` Python launch found by the commands has a row with disposition and owner; no row says "TBD". `rg -n 'TBD|\?\?' features/2026-11-06-python-retirement/inventory.md` returns nothing.

## Phase 2: Foundation (shared library, bootstrap, guard skeleton)

Goal: everything every port needs, so Phase 3 tasks run in parallel without touching shared files.

### Wave 2 (tasks 2.1–2.4 run concurrently; each owns disjoint files)

- [ ] **2.1 Dependency surfaces** — R7. Owns `scripts/Cargo.toml`, `ci-planner/lib/Cargo.toml`, `evidence-client/lib/Cargo.toml`.
    - Add `ci-planner` and `evidence-client` (path, `default-features = false`) as optional deps behind `build-tools`; No HTTP client is added (R7: `gh` shells out).
    - If either crate's default feature set pulls `gix`/`sniff`/`duckdb`/`cargo_metadata`, add `[features]` to that crate (`plan` / `contracts`) so the plan types, validator and evidence contract types compile without them; the crates' own default features stay unchanged. Add the `cargo tree` test from R7 as an `include_str!`-free test in `scripts/` that runs `cargo tree` and is gated like the existing archive tests.
    - Add the new `[[bin]]` entries from R3 with the stated `required-features`, and update the Cargo.toml header comment to describe the levels and each new bin.
    - Risk: Cargo feature unification across the workspace; verify with `cargo build -p repo-deps --no-default-features --bin ci-rollup` still linking none of the monorepo crates (`cargo tree -p repo-deps --no-default-features -e normal` lists only anyhow/quick-xml/serde/serde_json/toml).
- [ ] **2.2 Shared library** — owns `scripts/lib.rs`, `scripts/ci-tools/{mod,args,json,gh}.rs`, tests.
    - `args` (R5), `json::load` (R10), `Gh` trait + `GhCli` real impl + `FakeGh` for tests (records calls, replays frozen responses), a `Clock` trait (R9 normalization), `Process` helper that never inherits secrets unless the module declares them.
    - Public result types: `ToolError { location, message, exit: i32 }` rendered as `error: <location>: <message>` on stderr.
    - Tests: the R10 loader matrix, once.
- [ ] **2.3 Launcher and bootstrap** — owns `scripts/ci/tool.sh`, `scripts/ensure-ci-tools.sh` (Python removal only), `scripts/init.ps1`, `scripts/cargo-path.sh` if it needs the new directory.
    - Implement R8's `tool.sh`. Tests in `tools/test-toolkit/tests/` (new `tool_launcher_contracts.rs`, L1): prebuilt directory wins; missing binary with no cargo → exit 127 and the exact message; the level table in the script equals the `required-features` in `scripts/Cargo.toml` (parse both and compare); no fallback path calls an interpreter.
    - Delete `ensure_python`, `activate_windows_python`, the `brew install python`/`apt-get install python3`/`dnf`/`pacman`/`apk` lines and the `python3 -c` assertion; keep every other tool provision untouched; `scripts/init.ps1` loses lines 36–41. `ensure-ci-tools.sh` and `init.ps1` are shell/PowerShell: confirm with `bash -n` and `pwsh -NoProfile -Command '[void][scriptblock]::Create((Get-Content -Raw scripts/init.ps1))'` when `pwsh` exists; the tests above cover Bash.
- [ ] **2.4 Guard skeleton** — owns `tools/test-toolkit/src/no_python.rs`, `src/lib.rs` export, `tests/no_python_automation.rs`, `tests/fixtures/no_python/**`.
    - Implement R14's scanner and fixtures and the tests **for the scanner against the fixtures**. The test that scans the real tree is written but gated with `#[ignore = "enabled in Phase 5"]` and enabled by task 5.3 (the tree cannot pass before then). Record the ignore in the log.
    - The tracked file list comes from `sniff`'s repository API; outside a git checkout the test fails with `no-tracked-file-list` (the check has no archive mode). The check is scheduled through the narrowed cells `docs/cicd/test-inputs.md` defines.

Checkpoint: `just test repo-deps`, `just test test-toolkit` (the new files), `just lint` in `scripts/` and `tools/test-toolkit/`.

## Phase 3: Port and switch callers

Goal: each cohesive group is ported **with its callers and tests in the same task**, goldens first (R9). Wave 3 groups share no files; Wave 4 depends on Wave 3's libraries.

### Wave 3 (tasks 3.1–3.4 and 3.8 run concurrently)

- [ ] **3.1 Dev helpers** — bins `dev-edit`, `shipped-schemas`; `repo-ops dependency-report`.
    - Files: new `scripts/dev-edit.rs`, `scripts/dev-edit-tests.rs`, `scripts/shipped-schemas.rs`, `scripts/shipped-schemas-tests.rs`, `scripts/repo-ops/dependency_report.rs`; callers `justfile` (lines ~90, 377, 1024, 1149, 1207, 1282, 996/1523 comments), `scripts/kache-host.sh` (six embedded programs and the `python3()` shim at line 143), `sniff/justfile:235`, `prompts/dependency-upgrade.md:45`, `scripts/dependency-report/README.md`; tests `tools/test-toolkit/tests/{kache_config_merge_contracts,kache_host_contracts,kache_init_contracts,kache_ensure_contracts,kache_status_contracts,shipped_schemas_coordinator_contracts}.rs` and `tools/test-toolkit/tests/common/kache.rs`.
    - `dev-edit kache-config-merge FILE TABLE KEY VALUE…`: same argument shape as the script. Preserve: replace an existing `key =` line in place keeping indentation and trailing `# comment`; refuse a multi-line value there; insert a missing key at the table's end; append the table when absent; booleans `true`/`false` exactly, everything else a quoted string; write to a temp file, parse the whole result with `toml` and check each requested key, then rename over the original keeping a **dated backup only when content changed**; on any validation failure exit non-zero and leave the original untouched. Goldens: comment preservation, hand-tuned caps, missing table, multi-line refusal, validation failure, unchanged-content no-backup, unwritable directory (interrupted write: the temp file is removed).
    - `dev-edit` further subcommands, one per embedded program, each named for what it answers and printing exactly the lines its Bash caller parses today (read each program, freeze its output): `toml-state` (the `config state=present|absent|unparseable` line; the `python3-without-tomllib` state disappears because Rust always parses), `json-field` (the `kache daemon --json` reader of `justfile:1207`), `kache-doctor-summary` (kache-host.sh:665/703), `cargo-home-probe` (kache-host.sh:863), `pin-toolchain VERSION` (replaces `justfile:377`; same single-`channel`-line assertion), `target-dir` (replaces `sniff/justfile:235`; reads `cargo metadata` JSON on stdin).
    - `shipped-schemas`: same all-or-nothing contract: run the three generators (`simplified-schema -> darkmatter -> claudine`) in dependency order passing `--lower <owner>=<path>`, write all three only after all are accepted via sibling temp files then renames, leave all three files untouched and no temp file on any refusal; keep `--root` and `--generator` for its contract tests. Frozen failure fixtures prove a refusal by the second and third generator publish nothing.
    - `repo-ops dependency-report`: same `target/dependency-report/run-*/` layout, index states (`collecting` while interrupted, success/failed/skipped), raw stdout/stderr kept separately, JSON artifact only on valid JSON, default vs all-feature graphs separate, partial collection exits 0, init/write failure fatal, root-manifest-only fallback when every metadata command fails. Update the prompt line to `scripts/ci/tool.sh repo-ops dependency-report` and README (overview only; the command reference moves to `scripts/docs/dependency-report.md`, per the README rule in `CLAUDE.md`). A claudine `compose --dry-run` smoke with a fake `cargo` on `PATH` in a temp workspace proves the prompt still composes.
    - Risk: the kache scripts run on native Windows via MSYS; the golden tests assert `\n`-only output and `/`-paths for the `B:/kache` form (R17).
- [ ] **3.2 In-cell producers** — bin `ci-cell` (`ci_tools::{cell_contract,completion,build_status,storage_sample,companions,observations}`).
    - Python sources: `cell_contract.py` (366), `completion.py` (1116), `build_status.py` (233), `storage_sample.py` (452), `companion_suites.py` (201), `suite_runner.py` (96), `hosted_observations.py emit` (954; `publish/recover` go to 3.3), `tool_guard.py` (101), `pending_contracts.py` (90). Callers: `_package-ci.yml` (lines ~200, 367, 453, 659, 948, 1073, 1120, 1178, 1327–1333 the clippy timer `python3 -` heredoc, 1423, 1523), `_wsl-ci.yml` (132, 158, 902, 938), `ci.yml` (718–854 `storage_sample.py`), `scripts/ci/produce-owner.sh:24–28` (the `["python3", $script,…]` JSON argv becomes the `tool.sh` argv), `just/devops.just` expected-manifest recipes that mention `completion.py`.
    - Preserve: producer completeness (expected-test manifest vs reports; a test with no report fails even when a skip approval names it), check/lint completion meaning, approved observed skips, governed gap handling, retry classification that never turns a real test failure into an infrastructure interruption, `counts: null` with the registry's reason (never an invented `0`), the five-or-more distinct exit statuses documented in each module's docstring (read them into the sheet), `--backend-proofs` validation, the non-ASCII check mark in `completion` output (UTF-8, no `PYTHONUTF8`). The clippy duration timer heredoc becomes `ci-cell timed -- <command>` printing the measured seconds and passing the command's status through; its "macOS `/usr/bin/python3` is 3.9" caveat comment is deleted.
    - Goldens must cover: malformed plan; missing report; approved skip; governed gap; partial runner loss in the report set; retry marker; duplicate expected id; unknown cell; interrupted write (the output is written via temp+rename, as the Python does).
    - Suite runner behavior: `companions` runs every suite attached to the `{environment, gate}` cell in one process, one record per suite with outcome, counts and command duration; Vitest `--reporter=json` counts parsed in Rust; the `Rust nextest` suites are not companions.
- [ ] **3.3 Workflow decisions** — bin `ci-run` (`ci_tools::{runner_loss,publish_gaps,reuse,diff_scope,workflow_reading,integration_release,post_merge,schema}`).
    - Python sources: `runner_loss.py` (655; R1), `publish_gaps.py` (375), `reuse_validation.py` (661, remaining subcommands only: `check`, `record`, `certify`, `nightly-anchors`/`post-merge-anchors`, `find-validation`), `diff_scope.py` (128), `workflow_reading.py` (315), `integration_release.py` (146), `hosted_observations.py publish/recover`, `post_merge*.py`, the `schema.py` CLI. Callers: `ci.yml` (109, 216, 231, 259, 300, 321, 341, 366, 540, 991, 1136, 1217, 1234), `_area-ci.yml` (159, 287), `ci-infra-retry.yml` (60), `area-drift.yml` (71), `build-integrations.yml` (41), `post-merge.yml` when present.
    - `runner_loss decide/attribute` (R1): GitHub reads through `Gh`; wait/backoff up to the 15-minute rate-limit window through the `Clock` trait so tests do not sleep; the decision never classifies a job with a real test failure step as infrastructure; frozen historical job-name forms are a golden table.
    - `publish_gaps`: one `neutral` check run per governed unexpired gap; the only job holding `checks: write` stays that job; a real failure outranks a gap; tests use `FakeGh` and assert the exact request bodies.
    - `diff_scope`: reads `git diff --name-status -z` from stdin and the untracked list from argv, emits the NUL-delimited tail; the Rust writer in `scripts/ci-push/git.rs` and this one are consolidated into one function in `ci_tools::diff_scope` and `ci-push` calls it (ci-push is `local-tools`, which includes `build-tools`); the `ci-push` duplicate is deleted. Goldens: rename, copy, delete, path with spaces/newline-free unicode, empty diff, unmerged status.
    - Tests: replace `test_runner_loss.py`, `test_publish_gaps.py`, `test_reuse_validation.py`, `test_schema.py`, `test_resolved_plan.py` (the non-planner remainder), `test_hosted_observations.py` (publish half) with Rust tests; the sniff area-drift contract (AC15) in `test_resolved_plan.py::AreaGroupingTests` becomes a Rust test in `scripts/` that the `area-drift` job and `ci.yml:991` run through `just test repo-deps` filtered to that test, keeping the job's purpose (it needs the real `sniff` binary).
- [ ] **3.4 Distribution** — bin `release-ops` (`release_ops::{distribution,installers,inspect_archive,native_notices,tap,verify_binstall,verify_runtime,run_suites}`).
    - Python sources: `scripts/ci/distribution.py` (2782), `scripts/distribution/{installers,inspect_archive,native_notices,tap,verify_binstall,verify_runtime,run_suites}.py`. Callers: `.github/workflows/distribute-binaries.yml` (every `"${PYTHON}"` line), `scripts/distribution/{build,verify,licenses,publish-tap}.sh`, `just/distribution.just` (lines 9, 18), `.github/actions/setup-dist/action.yml`, `.github/distribution/build-images.json` (the Docker build copies `inspect_archive.py` — it now copies a Linux `release-ops` binary into the image instead, same copy step as `build.sh:345`), `docs/distribution.md`.
    - Subcommands keep their names: `release-ops distribution {selection,build-matrix,stage,validate-plan,provenance,bundle,check-bundle,publish,rollout-candidate}`, `release-ops installers {harden,check-sums}`, `release-ops inspect-archive {archive,ldd}`, `release-ops native-notices {manifest,render}`, `release-ops tap {prepare,audit,formula-current,install-check,publish}`, `release-ops verify-binstall {fixture-check,manifest}`, `release-ops verify-runtime {run,combine}`; flags exactly as the Python.
    - Preserve: approval and rollout checks, immutable-upload checks, credential separation, verification vs publication (`publish` refuses a verification selection), `docs/deployment.yaml` read through `biscuit-file`'s `Yaml`. Tests drive publish paths against a fake GitHub (`FakeGh`) and a temp tap directory; a test asserts no code path calls `git push`/`gh release upload` without the `--execute` style flag the Python required (read the Python: where publication is gated by a flag or by event context, the Rust keeps the same gate and a test asserts the refusal text).
    - Shell wrappers keep their names and flags and become thin: `verify.sh`, `build.sh`, `licenses.sh` replace `"$PYTHON" … script.py` with `"$script_dir/../ci/tool.sh" release-ops …`; `PYTHON=${PYTHON:-python3}` lines are deleted; `pinned-python.sh` is deleted (R15) and `just/distribution.just` calls the wrappers directly.
    - The distribution tests (`test_distribution.py`, `test_inspect.py`, `test_installers.py`, `test_licenses.py`, `test_tap.py`, `test_verify_binstall.py`, `test_verify_runtime.py`) become Rust tests; fixtures under `scripts/distribution/fixtures/` stay as data.
- [ ] **3.8 Permission report** — R19. Owns new `scripts/ci/permission-scope.sh`, `darkmatter/lib/examples/permission_widening.rs` and the darkmatter module and L1 tests holding the decision logic, a new test-toolkit test file for the script (e.g. `tools/test-toolkit/tests/permission_scope_contracts.rs`), `.github/ci/permission-inputs.json`, `.github/ci/permission-report.md`.
    - Goldens first (R9), from `scripts/ci/permission_scope.py` and `test_permission_scope.py`. Port `scope` to the Bash script and `decide` to the example's `--decide` mode with identical outputs. The `ci.yml` job is **not** edited here; 3.7 switches it.
    - Add the test that the branch changes no `policy-files`/`default-schemas` path (R19), and record in the log that the cutover's own `permission-scope` run will report `uncompared`.

Checkpoint: `just test repo-deps`; `cargo nextest` for `test-toolkit` kache/shipped-schema contracts; each port task's smell-grep output in the log.

### Wave 4 (after Wave 3; tasks 3.5–3.7 run concurrently)

- [ ] **3.5 Release path** — `release_ops::release_path` plus the `release` package edit.
    - Python sources: `scripts/ci/release_path.py` (1525), `tools/test-toolkit/tests/fixtures/release_path/driver.py`. Callers: `.github/workflows/release-plz.yml` (91, 131, 185, 197, 245, 302, 317, 324, 335), `.github/actions/setup-release-plz/action.yml:28` (`python3 -` body becomes `release-ops release-path toolchain-pin`, same GITHUB_OUTPUT lines), the `release` crate's `propose` (`python3 -I scripts/ci/release_path.py update` → `release-ops release-path update`), `tools/test-toolkit/tests/ci_workflow_contracts.rs` release tests named in the release-process plan.
    - Port per R11. The driver is replaced by Rust tests that call `release_ops::release_path::run` with a fake `release-plz`, fake `gh`, and a temp git repo made by `git2`/`gix` in the test; case groups keep the same names as the old driver's (`release_path_case_groups_cover_every_driver_case` is kept and now enumerates the Rust cases).
- [ ] **3.6 Local validation** — bin `repo-ops` (`repo_ops::{seed,constraints,consolidation,evidence_index}`), `ci-push`, hooks, `just/ci-local.just`, `scripts/cross-check*.sh`.
    - Python sources: `seed.py` (422), `constraints.py` (618), `consolidation.py` (2826), `evidence_index.py` (201), `plan_fixtures.py` (186, a fixture helper: its Rust equivalent is a test-only module `scripts/ci-tools/plan_fixtures.rs` under `#[cfg(test)]`), `scripts/ci/fixtures/pre-push/affected_scope_stub.py`, `test_ci_local.py`, `test_cross_check.py`, `test_seed.py`, `test_constraints.py`, `test_consolidation.py`, `test_evidence_index.py`, `test_evidence_reuse.py`, `test_local_evidence.py`, `test_storage_sample.py`.
    - `constraints`: the `directory` subcommand (resolved store `<home>/.rusty-biscuit/ci-constraints/<repository>/`, `BISCUIT_CI_CONSTRAINTS_DIR` override) and the prohibition loader; the planner already takes typed `Prohibition` values (planner rule 12), so `repo-ops constraints` is the only reader of the store and converts files to those values.
    - `seed`: `just ci-seed` (`justfile:198`), proving Windows and WSL2 cells on the test rigs; the nightly reuses that proof per cell. The command that invokes the planner calls the `ci-planner` binary/library, never `affected_scope.py`.
    - `just/ci-local.just`: remove the `python=(…)` selector block and every `"${python[@]}"` call (lines ~107–210 and 233, 272–338, 592–593, 705, 817); the `selftest` loop over Python suites (line ~592) is deleted because its suites are nextest tests now; each former call becomes `scripts/ci/tool.sh <bin> …`. `ci-push`: delete `python.rs`, `PythonCommand`, the two env variables and every test of them (R15); the launch services that ran Python helpers call the Rust functions in-process through `PushServices` (the evidence-client plan already moves the evidence ones). `scripts/cross-check.sh` lines 318, 677, 960 call `tool.sh`.
    - `.githooks/pre-push` and the dispatcher need no change (they already launch `cargo run -p repo-deps … --bin ci-push`); the task proves that with a test that greps them for the absence of any interpreter name (the guard also covers it).
    - Risk: `consolidation.py` (2,826 lines) reads Cargo metadata and test targets; it needs `cargo_metadata` (in `local-tools`) and `sniff`; its tests were the heaviest Python suite, so its goldens are the largest; capture them from a minimal temp workspace made by the test, not the real repo.
- [ ] **3.7 Workflow and YAML switch** — owns `.github/workflows/*.yml`, `.github/actions/**`, `.github/ci/README.md`, `.github/ci/schemas/README.md`.
    - This task starts only after 3.2, 3.3, 3.4, 3.5, 3.6, 3.8 are merged into the worktree; it is the **single owner** of all workflow files so no two agents edit one YAML.
    - Replace each `python3 scripts/ci/X.py …` / `"${PYTHON}" …` with `scripts/ci/tool.sh <bin> <subcommand> …` (flags unchanged); add the bootstrap step of R8 to `ci.yml` scope/lint jobs, `_package-ci.yml`, `_area-ci.yml`, `ci-infra-retry.yml`, `distribute-binaries.yml`, `release-plz.yml`, `build-integrations.yml`, `area-drift.yml`; add the `cell_helper` plumbing and the guest `ci-cell completion` call to `_wsl-ci.yml`; remove `PYTHONUTF8`, the guest `python3` package, the `setup-dist` venv, and the Python comments naming deleted modules (rewrite them to name the Rust owner: Authoring discipline in `CLAUDE.md`).
    - `ci.yml` `permission-scope` job (R19): "Classify the change" checks for and runs `$TRUSTED/scripts/ci/permission-scope.sh scope …`; "Write the report" runs `cargo run -q --locked -p darkmatter --example permission_widening -- --decide …` in the trusted checkout (after "Set up the trusted toolchain", which already runs whenever `decision=compare`); the `python3 -I` calls and the job-header text naming the script are rewritten. In `ci_workflow_contracts.rs`, the permission-scope assertions (around lines 10208, 10214, 10301 today) assert the new commands and that the job still runs nothing from the candidate checkout.
    - Run `actionlint` over every changed workflow and `jq`/`yq` checks of the `.github/ci/*.json` registries.
    - Update `tools/test-toolkit/tests/ci_workflow_contracts.rs` (209 Python references) in this task only: each assertion that a step runs `python3 scripts/ci/X.py` becomes an assertion that it runs `scripts/ci/tool.sh <bin> <subcommand>`; assertions that pin Python-specific behavior (`PYTHONUTF8`, guest `python3`) are deleted with their tests; new assertions: the guest completion step uses the archive's `ci-cell` and installs no interpreter; the bootstrap step precedes the first `tool.sh` use in each workflow; `ci-gate` is unchanged and still contains no release-specific condition.

Checkpoint: `just test test-toolkit`, `just test repo-deps`, `actionlint`, `just ci-local --plan` (review the plan; it must select no new cells beyond narrowed test-input cells for the files changed).

## Phase 4: Parity and evidence checks

Goal: prove each port equals the old behavior while the old Python still exists, then record it, before any deletion. Single wave.

### Wave 5 (tasks 4.1–4.3 run concurrently)

- [ ] **4.1 Golden parity run** — for every module in the inventory marked `ported`, run the Rust test that replays its goldens (`just test repo-deps`, `just test test-toolkit`) and, separately, run the **old Python test suites one last time** (`python3 scripts/ci/test_*.py`, `python3 -m unittest discover -s scripts/dependency-report -p 'test_*.py'`, `python3 scripts/distribution/run_suites.py` via `scripts/distribution/pinned-python.sh`) to confirm the goldens were captured from a green baseline. Record results per module in the inventory (`status: verified`). Any module whose Rust replay differs after normalization is fixed in Rust (the Python is the contract) and rerun.
- [ ] **4.2 Hook and local-validation proof** — on this host: `just ci-local --plan` and `just ci-local` for the narrowed scope (no CI trigger), a dry hook run through the `ci-push` fixture tests, and `just ci-seed`'s unit tests against the fake rig. WSL2/Windows cells are exercised by CI evidence: record which cells the plan marks `execute ci` for this branch and cite `.claude/skills/os` for how each OS evidence is produced; if the host cannot run a required environment (Windows, WSL2), record it as **unavailable evidence** in the log, never as passed.
- [ ] **4.3 Release and distribution fakes** — end-to-end against fakes only: `release-ops distribution selection`→`stage`→`bundle`→`check-bundle` on the frozen selection fixture, `tap prepare/audit` on a temp tap, `release-path` refusal cases (incomplete credentials, verification selection to `publish`, missing approval) asserting exit status and that the temp tap and fake GitHub saw no write. Record that no real release, upload or tap was touched.

Checkpoint: inventory shows every ported row `verified`.

## Phase 5: Remove the interpreter requirement

Goal: delete Python and its plumbing, enable the guard, update docs.

### Wave 6 (tasks 5.1 and 5.2 run concurrently; 5.3 after both)

- [ ] **5.1 Delete Python** — owns deletions only.
    - `git rm` every `scripts/ci/*.py`, `scripts/distribution/*.py`, `scripts/dependency-report/*.py`, `scripts/{shipped_schemas,kache-config-merge}.py`, `tools/test-toolkit/tests/fixtures/release_path/driver.py`, `scripts/ci/fixtures/pre-push/affected_scope_stub.py`, `scripts/distribution/pinned-python.sh`, `scripts/ci/requirements-distribution.txt`, tracked `__pycache__` dirs, and the golden-capture helpers of R9. Keep `scripts/*/fixtures/**` data files.
    - Remove `capture-parity.ts` and the python-gated test leg (R15); reword the TS tests' "Python contract" text.
    - Remove the three `evidence-client` corpus generators and the `fixtures-check` recipe, and rewrite `evidence-client/docs/fixtures.md` and `evidence-client/tests/fixtures/qualification/README.md` as R15 says (this one doc edit belongs to 5.1 because it goes with the deletion).
    - Remove from `scripts/Cargo.toml` every `.py` entry of `companion-suites`, from `.github/ci/suite-registry.json` the matching entries, from `tools/test-toolkit/Cargo.toml` the `source-inputs` that named deleted files; fix the `ci-push-test-tool` bin comment ("gh/just/python/cargo stand-ins" → "gh/just/cargo").
    - `rg -n 'python|\.py\b' scripts .github just justfile tools prompts .githooks sniff/justfile evidence-client` and `git ls-files '*.py'` (checked against R14's whole-tree exclusions) and resolve every remaining hit by deletion or rewording; hits in comments naming deleted modules are rewritten to name the Rust owner.
- [ ] **5.2 Docs and skills** — owns `docs/`, READMEs, skills, `CLAUDE.md`.
    - Pages (audience: a developer with no repo experience; lead with what the reader can do, show one example per rule, add a Mermaid diagram for the bootstrap flow `tool.sh → prebuilt dir | cargo run → exit 127` and for the WSL2 guest flow): `docs/initialization.md` (no Python install step), `docs/releases.md`, `docs/kache-strategy.md`, `docs/distribution.md` (commands are `release-ops …`; the pinned-Python/venv text is removed), `docs/testing-strategy.md`, `docs/dependencies.md` (new optional deps `ci-planner`, `evidence-client`; no new third-party crate), `docs/cicd/{evidence,schema-versions,test-inputs}.md`, `docs/topics/ci-cd.md`, `.github/ci/README.md`, `.github/ci/schemas/README.md`, `scripts/README` content, `tools/test-toolkit/README.md` (the guard), `scripts/dependency-report/README.md` (overview) plus new `scripts/docs/{ci-tools,release-ops,dev-edit}.md` command references (README remains an overview; command/flag reference lives in `docs/`).
    - Skills: `.claude/skills/os/{SKILL,build-hosts,ci-evidence,ci-runners,windows,wsl,macos}.md` (remove interpreter provisioning and the WSL2 guest `python3` text; add: the guest runs the archive's `ci-cell`; the Windows `python3` MSYS shim facts are removed as no longer applicable), `.claude/skills/rust-devops/{SKILL,ci-cd,deployment-platforms}.md` (including its permission-report text, which names `permission_scope.py`), `.claude/skills/darkmatter/SKILL.md` (the `permission_widening` example gains `--decide`), `.claude/skills/rust-testing/{tiers-and-gating,fixtures,tier-filters,verification-scope}.md`, `.claude/skills/just/SKILL.md` and `.claude/agents/just-scripter.md` with its `.codex`, `.gemini`, `.opencode`, `.qwen` copies: replace every instruction to script in Python with Bash or a `repo-deps` Rust subcommand (all five agent copies identically).
    - `CLAUDE.md`: no Python mention exists to remove beyond the CI Structure text that names `affected_scope.py` (already the planner prerequisite's); update only what this feature changes: the OS section's "Windows and macOS traps" sentence if it names Python; add one bullet under "Best Practices" stating that repository automation is Rust/Bash and the guard enforces it.
    - Do not add a link from any `docs/` page to this feature or its date (rule in `CLAUDE.md`); document behavior in the page's own words.
- [ ] **5.3 Enable the guard** — after 5.1 and 5.2.
    - Remove the `#[ignore]` from the real-tree test of task 2.4; populate `exceptions.toml` with entries only for hits that are inert data inside a surface after review; each entry's `reason` states why it never executes. Expected result: no entries. Run it; fix every violation by editing the offending file, not by adding an exception, unless the hit is genuinely inert.
    - Add the mutation proof: a test that copies each `forbidden/` fixture into a temp tree and asserts the guard reports exactly that form.

Checkpoint: `just test test-toolkit`, `just test repo-deps`, `just lint` for `scripts/` and `tools/test-toolkit/`, `actionlint`.

## Phase 6: No-interpreter verification and review hand-off

Goal: prove the wrappers work with no Python launcher and finish the log. One wave.

### Wave 7 (tasks 6.1 and 6.2 run concurrently; 6.3 after both)

- [ ] **6.1 Isolated smoke** — new script `scripts/ci/smoke-no-python.sh` (Bash; scanned by the guard like any script) and a test-toolkit L1 test `no_python_smoke.rs` that runs it.
    - The script builds a temp `bin/` directory containing symlinks (copies on Windows) to every tool on the host's `PATH` **except** `python`, `python3`, `python3.*`, `py`, `py.exe`, `uv`, `pip*`; it sets `PATH` to that directory plus the Rust toolchain's `bin/` and the directories of `just`, `git`, `gh`, `jq`, `node`, `bash`; and it asserts `command -v python3` fails (the isolation proof: "a missing Rust or shell prerequisite must not masquerade as success" → it first runs each required tool's `--version` and fails with `missing prerequisite: <tool>` before testing anything).
    - It then runs through the actual wrappers, in a temp copy of the repository's relevant files and fake services: fresh bootstrap (`tool.sh dev-edit --help` after removing the prebuilt dir), planning (`just ci-local --plan`), hook/local validation (the `ci-push` fixture invocation), producer completion (`tool.sh ci-cell completion` over frozen reports), schema generation (`just shipped-schemas` against a temp root with the stub generator; plus the refusal fixture), config merge (`tool.sh dev-edit kache-config-merge` on a temp file), dependency report (`tool.sh repo-ops dependency-report` in a temp workspace), and release/distribution verification mode (`tool.sh release-ops distribution selection` + `check-bundle` on the frozen fixture; `tool.sh release-ops verify-binstall fixture-check` with the fake binstall). Each prints `ok: <name>`; any failure prints stderr and exits non-zero. No network, no `gh` writes, no tap, no release.
    - Windows and macOS differences: the script uses only POSIX tools plus `cygpath` when present; it is executed on macOS here and on Windows/WSL2 through the normal required-test evidence (this plan does not add a CI cell: the test sits in `test-toolkit`'s existing L1 suite and rides the existing scope rules).
- [ ] **6.2 Cross-platform review of changes** — read-only audit by a sub-agent (brief repeats non-interactive) of every `#[cfg(windows)]` and path-comparison site touched, against the `os` skill's traps; fix findings in Rust. Verify `cargo check -p repo-deps --all-targets` for the host and, if a Windows or Linux cross target is installed (`rustup target list --installed`), `cargo check --target <t> -p repo-deps --no-default-features --features build-tools`; targets that are not installed are recorded as unavailable.
- [ ] **6.3 Final verification and log** — after 6.1 and 6.2.
    - Run and record outputs in the log: `just test repo-deps`, `just test test-toolkit`, `just test-l2` for `scripts/` where defined, `just lint` (both areas), `actionlint`, the Phase 5 `rg` command (empty), `git ls-files '*.py'` (only the excluded paths), `just ci-local --plan` (executing cells reviewed; reuse qualifying evidence; an unavailable required environment is recorded as unavailable), `cargo tree` isolation test.
    - Tick every Definition-of-Done item in the log with its evidence; list departures from the spec (none are expected; record: `ci-rollup` not merged (R2), `capture-parity.ts` removed (R15), WSL2 guest uses the archive-shipped `ci-cell` (R8)), every user-visible command change (none: recipe names unchanged; internal Python commands became `tool.sh` subcommands), and everything the human should look at in review (the guard's surface list, `exceptions.toml`, the `ci-cell` archive change).
    - Set `status: implemented` and `implemented: true` in the spec only if every item is ticked; otherwise leave the spec untouched and say which items are open. Do not move the feature to `_completed` and do not commit.
