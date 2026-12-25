# Planner reference corpus

This directory freezes what the retired Python CI planner,
`scripts/ci/affected_scope.py`, decided for a set of real pushes and focused
synthetic requests, together with everything it read to decide it. Each case
can be replayed without a network, a Rust toolchain, or the repository's Git
history, and the Rust `ci-planner` must produce the same bytes from the same
records.

## Check the planner against the corpus

```sh
just reference-replay    # from ci-planner/
```

The replay (`lib/tests/l1/reference.rs`) rebuilds each case from its
records, answers every checkout read and subprocess from them, and compares
the exit status, the error, the stdout projection, and the canonical plan
written by `--plan-out` with the frozen ones. A subprocess with no tape, an
unused tape, or a read of a file the case did not record is a failure too.

### Historical tools: `capture.py` and `harness.py`

`capture.py` and `harness.py` run the Python planner itself, so they work
only from a checkout that still has `scripts/ci/affected_scope.py`; the last
revision that has it is `41df3cce5`. There, `capture.py --check` replays the
corpus through the Python planner (it prints `ok` or `FAIL` per case and
exits 1 when any case differs):

```sh
python3 -I ci-planner/tests/fixtures/reference/capture.py --check
python3 -I ci-planner/tests/fixtures/reference/capture.py --check --case pr-docs-hook
```

Both replays change one recorded input. The corpus was frozen before
`ci-planner-cli` joined the release allowlist, and the planner refuses a
`release-plz.toml` whose enabled packages differ from today's allowlist, so
each replay appends a `[[package]]` entry enabling `ci-planner-cli` to the
frozen `release-plz.toml` (`RELEASE_ALLOWLIST_AMENDMENT` in `capture.py` and
in `lib/tests/l1/reference.rs`). No case names the planner as a release
candidate, so no frozen plan moves.

Recapturing the corpus also needs the Python planner, so it can only be
done from such a checkout:

```sh
python3 -I ci-planner/tests/fixtures/reference/capture.py               # every case
python3 -I ci-planner/tests/fixtures/reference/capture.py --case NAME   # one case
```

Capture needs this repository with the commits named in `capture.py`, Cargo,
and a built `ci-build` helper at `target/debug/ci-build`
(`cargo build --manifest-path scripts/Cargo.toml --bin ci-build`). It works under
`/tmp/ci-planner-reference/` and never writes a ref here.

## What a case holds

`manifest.json` names the reference planner: the Git blob and SHA-256 of each
planner file as it was read (the working tree may hold uncommitted planner
edits), the handoff commit, the resolved-plan versions, the evidence-client
version, and each case's digests. Each `cases/<name>/` directory holds:

| File | Contents |
|---|---|
| `case.json` | the request and every input, described below |
| `plan.json` | the canonical plan `--plan-out` wrote, absent when the planner refused the request |
| `stdout.json` | what the planner printed: the legacy `scope.json` projection, or the resolved plan with `--resolved-plan` or `--release-packages-file`; empty on a refusal |

`case.json` records:

- `argv`, with `{root}` for the sandbox and `{out}` for the directory holding
  the argument files and `plan.json`;
- `argument_files`: the NUL argument tail, anchor document, release request,
  carried plan, accepted cells, and so on, by blob digest;
- `path_lists`: the changed, deleted, and renamed-from lists the diff
  produced, for reading;
- `policy_date`, the day `date.today()` returns, and `environment`, the
  pinned variables (`BISCUIT_CI_EVIDENCE_AUTHORITY` among them);
- `inputs`: every file the planner read (by blob digest), every directory
  it listed (names and kinds), and every path it checked for existence;
- `tapes`: every subprocess, as argv, working directory, the digest of its
  standard input, exit status, standard output (by blob digest), and
  standard error. These are `git`, `cargo metadata`, and the `ci-build key`
  helper, whose request and answer pairs are also build-key test vectors;
- `canned`: the fixed answers given to `evidence-client verify` and
  `release-guard check` instead of running them;
- `expected`: exit status, error, standard error, and the digests of
  `plan.json` and `stdout.json`.

`blobs/` holds the content-addressed bytes, named by SHA-256.

### Stored inputs are minimal, and proven equivalent

A real checkout's test-input search reads thousands of files. A case stores
less, and capture proves the planner decides the same thing from it:

- a Markdown file keeps only its `::file` lines;
- a Rust file that holds no literal the search could match and no indented
  module declaration keeps only its module declarations, the attribute lines
  above them, and its test markers;
- a listed or checked path that was never read is an empty file.

After recording, capture replays the minimized case and keeps it only when
the result is byte-identical to the real run; otherwise it stores more
(`inputs.minimization`: `structure`, then `markdown`, then `none`). So a
stored file can differ from the commit's file, but never in a way the planner
can observe.

## The cases

Real cases plan commits of the branch that carries the landed post-merge
schedule, where `push` and `workflow_dispatch` schedule Windows and WSL2.

| Case | Request |
|---|---|
| `pr-docs-hook` | five CI documents, as the pre-push hook plans a pull request (argument file; legacy stdout) |
| `pr-darkmatter-ci` | a one-file darkmatter fix, as `ci.yml` plans a pull request (argv lists) |
| `pr-claudine-all-os` | deletions and renames with the `ci:all-os` override |
| `push-tooling` | a Just recipe and tooling files on a push |
| `pr-feature-resolved` | an 82-path feature commit with a deletion, printing the resolved plan |
| `push-darkmatter-proven` | the darkmatter fix on a push its pull request proved |
| `post-merge-full-recovery` | post-merge plan without readable anchors, authority paused |
| `post-merge-certified-anchor` | post-merge plan from a certified Windows anchor, the other environments in full, generation 11; the fixed verifier blocks nothing |
| `post-merge-reopened-cell` | the same plan when the fixed verifier reports one qualifying Windows failure: that inherited cell reopens |
| `dispatch-full` | a manual full run |
| `seed-windows-wsl2` | `just ci-seed`'s Windows and WSL2 request |
| `release-readiness` | a release-readiness plan for two candidates, one not enabled |
| `release-guard-rejected` | a verified forge comparison the trusted guard rejects |
| `release-guard-error` | the same comparison when the guard fails |
| `apply-hook-evidence` | the hook's evidence overlay on `pr-docs-hook`'s plan |
| `refuse-environment-without-all` | a usage error: exit 2, no plan |
| `refuse-malformed-anchors` | a malformed anchor document: exit 1, no plan |
| `a816f1447-proven-push` | a changed library with an unchanged direct consumer, on a proven push: no Linux dependents check, WSL2 executes, Linux is only WSL2's producer |
| `a816f1447-unproven-push` | the same push without proof: one Linux check compiles the consumer |

The two `a816f1447` cases are synthetic: capture builds a two-package
workspace with the landed environment table and runs the real `cargo
metadata` and Git over it. Every other case reads a real commit.
