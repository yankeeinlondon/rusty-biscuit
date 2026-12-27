# CI evidence schema

Use the [SimplifiedSchema catalog](../../schemas/ci-evidence.yaml) to inspect
the evidence CI currently records. It describes existing records, not a new
release-readiness format. The executable authority remains
[`scripts/ci/schema.py`](../../scripts/ci/schema.py), together with the reuse
verifier in [`local_evidence.py`](../../scripts/ci/local_evidence.py).

## Choose a record type

The catalog exposes two document types and their component types:

| Type | Version | What it records |
|---|---|---|
| `observation_collection` | 3 | One commit and environment's independently produced observations, stored in Git notes under `refs/notes/ci-local/<environment>` |
| `validation_receipt` | 2 | One host run containing measured results for one or more package/gate cells; also the input used to create hook observations |

An observation records one attempt at one **cell**: a Cargo package, an
environment, and a gate (`lint`, `check`, `L1`, `L2`, or `browser`). The
environment belongs to the collection; the package and gate belong to the
observation's cell. Package areas do not identify evidence.

For example, a collection for `macos-latest` can contain an observation for
`biscuit-hash` at `L1` and another for `biscuit-hash-cli` at `L1`. A retry adds
another observation and explicitly names the observation it retries.

Version-1 receipts remain readable under legacy rules but are not described
by this catalog. Plans, scope receipts, expected-test manifests, completion
records, and per-environment coverage certifications are separate documents; their
owners and versions are listed in [CI schema versions](schema-versions.md).

## Read and use the grammar

The catalog uses [Darkmatter's SimplifiedSchema grammar](../../darkmatter/docs/topics/schemas/definition.md).
`required` marks a required property, `[]` denotes an array, `literal(3)` fixes
a version, and `->` explains a field. Named types keep the shared cell shape
identical in both document types.

To validate a sample with `md`, wrap its data in Markdown frontmatter and
reference the appropriate named type. For a sample saved at the repository
root as `evidence-example.md`:

```yaml
---
$schema:
  evidence: observation_collection(required)@./schemas/ci-evidence.yaml
evidence:
  schema_version: 3
  environment: macos-latest
  head: "0123456789abcdef0123456789abcdef01234567"
  tree: "89abcdef0123456789abcdef0123456789abcdef"
  observations: []
---
```

Run `md schema validate --disable baseline-schema --disable schema-triggers evidence-example.md`.
The empty collection is structurally valid and proves no cells. Use
`validation_receipt` instead for version-2 receipt data. The wrapper is for
schema inspection; persisted evidence remains JSON without a `$schema` field.

## Shape is not verified evidence

The catalog describes field shapes. It does not replace the current runtime
validators or prove that a record qualifies for reuse. In particular:

- SimplifiedSchema accepts explicit `null` for optional fields. Runtime
  validators reject explicit null for fields such as `retry_of`, `build`, and
  `features`; omit an unused field instead. JSON Schema numeric validation
  also does not enforce the runtime's exact integer representation for version
  numbers. Raw evidence loading rejects duplicate keys, nonfinite numbers,
  and trailing content.
- Counts must satisfy `total = passed + failed + skipped + errored`. A complete
  failing cell needs failing test names or a true `failure_detail_truncated`.
  `test_filter`, the selection of a run of only some tests, cannot be blank.
  `filter_kind` beside it says why they were selected: `test-code` is
  permitted for an L1, L2, or browser cell, `test-input` for an L1 cell only.
  An absent `filter_kind` means `test-input`, and writers leave it out for
  that kind, so older records keep their bytes and IDs. A `filter_kind`
  without a `test_filter` is refused.
- A `hosted` producer must name `workflow`, `run_id`, and `attempt`; a `seed`
  producer must name `seed_id`. A hook observation must omit `proof`. A
  passing non-hook observation requires proof including a completion record
  digest; a failing non-hook observation may omit proof altogether.
- A complete cell must cite its report in `reports`. A `host-dir` reference
  requires a nonempty `producer.host.report_dir`. Report bytes, digests, and
  availability are verified separately. Paths are strings describing the
  producing host or artifact, not files that must exist on the reader's host.
- Observation IDs must equal their content identities. IDs must be unique
  and sorted; retry links must name observations of the same cell within the
  collection and cannot form cycles. Publication refuses collections larger
  than 256 KiB.
- Reuse requires qualifying passing evidence and complete execution, matching
  inputs, features, and applicable backend requirements. Input equivalence is
  recomputed rather than accepted from the stored identity. Narrowed
  evidence requires the same filter, the same kind, and the exact tree.
  `test-input` evidence can qualify across hosts; `test-code` evidence
  qualifies only in its own environment, as described in [test inputs](test-inputs.md).
- Retry links and commit ancestry determine supersession. Timestamps do not.
  A deliberate retry at the same commit is a `just cross-check` leg: before
  it runs it names the earlier `main` observation it retries, and its
  publication carries that observation and its reports unchanged into the
  new collection, so the link resolves. A predecessor it cannot carry (a
  hosted run's, or one whose reports are gone) is not named, and the leg is
  recorded unlinked, so it clears nothing. A pre-push hook run retries
  nothing: a same-head hook attempt stays unordered beside the earlier one.
  A newer qualifying failure or an unordered pass/fail conflict prevents an
  older passing result from silently satisfying coverage.

Some producer fields have intentionally broader runtime checks than their
usual values suggest: for example, proof digest fields are checked as
nonempty strings by the structural validator. The catalog preserves that
shape instead of imposing a new digest format. Conversely, counts and the
failure-detail flag describe the intended producer types; some legacy
validator checks are looser. The catalog is documentation, not a stricter
replacement validator wired into CI.

The existing [evidence contract](../../.github/ci/schemas/README.md#observation-collection)
describes storage and verification in more detail. Release readiness must use
those checks and the canonical coverage plan; schema validation alone is not
a release approval.

## When a result is reused on a later commit

A cell that passed on one commit does not run again on a later one when
nothing it reads has changed. Each result records a **gate-input identity**, a
digest of the source files, shared configuration, and Just recipes the cell
depends on, and a later commit computes its own to compare.

For example, editing `biscuit-file/lib/tests/l1/main.rs` runs `biscuit-file`'s
tests again but leaves an earlier `sniff` pass valid, because no
`sniff` build compiles that file. Editing `biscuit-file/lib/src/lib.rs`
invalidates both. [Input identity](../../evidence-client/docs/input-identity.md)
explains exactly what counts.

If a digest cannot be computed, for example because a shallow clone lacks a
commit, the older result is not reused and the cell runs.

**Who computes it.** Only the Rust evidence client does. On the Git-note path
the Python scripts ask it through `ci-planner notes-helper`. A hosted test job
and the job that publishes notes have no planner, so the scope job computes
the identity of every planned cell and uploads them with the plan:

```mermaid
flowchart LR
    scope["scope job<br/>hosted_observations.py identities"] -->|"plan artifact:<br/>resolved-plan.json<br/>gate-input-identities.json"| test["test job<br/>hosted_observations.py emit"]
    test -->|observation| publish["publish-observations<br/>hosted_observations.py publish --identities"]
    scope -->|the same file| publish
```

```json
{"schema_version": 1, "head": "<commit>", "plan_digest": "<sha256 of the plan>",
 "cells": [{"package": "sniff", "environment": "ubuntu-latest", "gate": "L1", "identity": "<64 hex>"}]}
```

`publish` refuses an observation when the file is for another head or plan, or
states another identity for the cell. A cell the file omits is not recorded.
When every job of a run is started again, the scope job plans again;
observations the first attempt made under its own plan are left out, because
that attempt already published them.

Without the file the run still tests everything it planned. It only records
nothing, so a later run cannot reuse it.

## The evidence store service

The [evidence store](evidence-store.md) is an optional, private service that
can hold copies of these records and the report files they cite. It is a
tool, not part of CI: evidence reaches it only when someone sends it
explicitly, and nothing reads it to decide reuse or coverage. The
[evidence authority](#evidence-authority-and-expiry) decides whether Git
notes or the R2 bucket is authoritative.

## Evidence authority and expiry

Read `python3 scripts/ci/evidence_client.py authority` before diagnosing a
reuse result. The authority is the committed file
`.github/ci/evidence-authority.json` on the canonical repository's current
`main`; a missing, denied, or invalid read prints `paused`, and the launcher
says why on stderr. In `notes`, bootstrap uses the Git-note readers and
publishers. In `paused`, CI retains artifact inputs for recovery and grants no
reuse. In `r2`, the client checks the private bucket and qualified public inbox
refs. An expired report cannot qualify a result. See
[ingestion and recovery](evidence-ingestion.md) and the
[R2 operator guide](../../evidence-client/docs/operations.md).

The local callers also read the activation decision, which says which
generations they write. Run it to see what a push, a rig leg, or a seed pass
will do:

```bash
python3 scripts/ci/evidence_client.py activation
# {"authority":"r2","credit":true,...,"plan_generation":14,"proof_writes":"legacy","reason":"pin-absent","state":"legacy","writes":true}
```

The decision is made from two things read at the same canonical `main`
commit, the authority and the committed client pin
(`.github/ci/evidence-client-pin.json`), plus what the running client itself
advertises:

```mermaid
flowchart TD
    A{"Authority on main"} -->|notes or paused| L[legacy]
    A -->|r2| P{"Pin on main"}
    P -->|absent, or not read| L
    P -->|unreadable or malformed| R[refused]
    P -->|advertises fewer than the required generations| L
    P -->|advertises all of them| C{"This client advertises them?"}
    C -->|no| R
    C -->|yes| G[active]
```

When the client cannot answer at all (it is too old to have the command, it
fails, or it prints anything but a valid decision), the launcher
(`scripts/ci/evidence_client.py`) decides only what this rule decides
without a client: `legacy` for `notes` and `paused`, and for `r2` when the
caller names no pin; otherwise `refused` with the reason
`client-unavailable`. Whether main's pin enabled the new generations is then
unknown, so the work runs, earns no credit, and records nothing.

| State | Pre-push hook, `just cross-check`, `just ci-seed`, `just ci-local --plan`, hosted CI |
| --- | --- |
| `legacy` | Plan generation 14 (the default) and version-1 records: no new flag is passed. |
| `active` | `--plan-generation 15` for the planner and the `--apply-to` overlay, version-2 records (`--proof-writes attempt-proof` for a rig leg). |
| `refused` | Nothing is verified, so every planned cell runs; nothing is recorded or published, and the reason is printed. The gates' exit status is unchanged. Release admission refuses instead, because readiness is read from evidence. |

Only canonical main's pin can select `active`: building a branch whose client
advertises the new generations changes nothing until main's pin does. Passing
tests prove the decision and the capture path against fixture pins and fake
stores; they say nothing about what is deployed. Whether the new generations
are live is decided only by what `main` commits, so read it with the two
commands above rather than inferring it from a green build. See
[activating the attempt-proof generations](../../evidence-client/docs/cutover.md#activate-the-attempt-proof-generations)
and the [rollout order](schema-versions.md#attempt-proof-generations-and-their-rollout).

## A lint you already ran

`just _lint` runs Clippy, and so does CI's Linux lint. When you push, the
pre-push hook records the lints it ran, and CI can use a passing one in place
of its own. You do nothing extra.

A lint on Linux can always be used. A lint on a Mac or on Windows can be used
only on a pull request, and only for a package whose code is the same on both
systems. `just lint-portability` says which packages those are.

`just ci-local --plan` prints what a recorded lint satisfied, and the run
report on GitHub uses the same words:

```text
Linux lint satisfied by a recorded lint
  alpha: lint satisfied by macos-latest (local)
  beta: lint satisfied by ubuntu-latest (local); still to run: archive-path-guard
```

```mermaid
flowchart TD
    A["just _lint passes on your machine"] --> B{"Which system?"}
    B -->|Linux| D
    B -->|macOS or Windows| C{"Pull request, and the<br/>package is portable?"}
    C -->|no| R["CI runs the Linux lint"]
    C -->|yes| D{"Same code, compiler,<br/>flags, and features?"}
    D -->|no| R
    D -->|yes| E["CI skips Clippy and runs<br/>only the cell's other checks"]
```

| Situation | What CI does |
| --- | --- |
| your lint failed | runs it. A newer failure also cancels an older pass |
| `beta` has `#[cfg(target_os = "linux")]` code and you lint on a Mac | runs it; the plan names the file and condition |
| the lint cell also runs the archive-path guard or a script syntax check | runs those checks, without Clippy |
| the evidence authority is `paused` | runs it |
| you merge a pull request whose Linux lint came from a Mac | the push to `main` does all of that package's Linux work, lint included |
| you merge the pull request that changed `beta`, whose Linux lint CI ran | the push to `main` lints `beta` on Linux again, and runs nothing else of it there |

The record always says where the lint really ran. A Mac's lint never counts as
Linux's own, for a push, a full run, or a release.

The last row applies to every package that `just lint-portability` refuses for
macOS or for Windows, whether or not you linted it yourself. The hook does not
record a lint that CI could not use, so CI cannot tell your unusable lint from
no lint, and treats both the same. A package that both systems may lint for
Linux, and whose lint CI ran on Linux, is not linted again. Neither is one whose
Linux lint came from a recorded lint on a Linux machine.
[When a merge skips Linux](../topics/ci-cd.md#when-a-merge-skips-linux) shows
how the push learns which packages to lint.

A lint does not need a test beside it. Suppose every test of `alpha` was
already proved, so your push runs only its lint. The hook still records the
result, passed or failed, and prints what it published:

```text
Published 1 macos-latest lint or check result(s) for 4f0c2ab19 (base 9d31e7705). Reports retained under …
```

The same holds when the tests ran but could not be recorded, for example
because a report is unreadable. The hook says the tests are not recorded, CI
runs them again, and the lint counts on its own.

## Worked examples

Each example names the command a developer runs, what it prints, and what is
recorded. They assume the authority is `r2` and the activation decision is
`active` unless they say otherwise; under `legacy` the same commands write
version-1 records without attempt proofs, and under `paused` every attempt is
kept as a local pending bundle and nothing is submitted. Output is abridged
with `…`; host names, keys, and commit IDs are placeholders.

A rig leg (`just cross-check`, and `just ci-seed`, which runs it) publishes
only for a clean checkout of a committed head. Where that head is decides its
scope, exactly as for a pre-push hook run, and the rig decides nothing:

- a head `origin/main` reaches records under `main`'s scope;
- an unmerged head on a branch (`git switch feature && just cross-check alpha
  --os windows`) records under that branch's scope, which the branch's pull
  request reads; protected ingestion moves it to `main` only once `main`
  reaches the commit, or through promotion after its pull request merges;
- a detached head `origin/main` does not reach, or a local `main` ahead of
  `origin/main`, is declined with "… has no verified scope …" or "… is not
  main's history …".

A run of an uncommitted tree is shipped as a throwaway commit and declined
with "the remote tested tree … is not this head's tree …". `just ci-seed`
still pins a revision `origin/main` reaches, because it exists to seed
post-merge evidence.

### A qualified native Windows run

Native Windows is native-capable: a native run there can satisfy the
`windows-latest` L1 cell without building an archive.

```sh
git switch --detach origin/main
just cross-check biscuit-hash --os windows --mode native
```

```text
evidence generations: active (enabled): canonical main's authority is r2 and its pin advertises the attempt-proof generations
mode: native — the native recipes with the default features:
  windows  native windows-latest

== windows (build-win, native) ==
capture: cells biscuit-hash/windows-latest/L1
capture: mode native
capture: reusable
…
cross-check: published a passing windows-latest observation for biscuit-hash at 1a2b3c4d5.

cross-check summary for biscuit-hash:
  windows  pass
```

The remote runs `capture begin` before and after the tests, and the
orchestrating host judges the leg by those two sessions. The leg's report,
expected-test listing, and completion record are kept under
`$BISCUIT_CI_EVIDENCE_DIR/<head>/windows-latest/biscuit-hash-L1-<run id>/`,
and a version-2 cell record whose attempt proof says the run was native, on
Windows, for `x86_64-pc-windows-msvc`, is staged as a pending bundle and
submitted to the public inbox. A later run whose `biscuit-hash/windows-latest/L1`
cell has the same [gate inputs](#when-a-result-is-reused-on-a-later-commit) can reuse it once the verifier reads that
proof.

The proof's compiler, flags, Cargo configuration, linker, and runner tools
are what the Windows host itself reported: before the tests, the remote runs
`evidence-client capture observe` in the checkout and prints the result as a
`cross-check-observed:` line. On a Windows host with nothing configured that
is `link.exe`, no flags, and no Cargo configuration, which is what the
`windows-latest` record says, so the proof qualifies. The verifier also
compares the compiler with the plan's `rust_toolchain` (the committed
`rust-toolchain.toml` channel): a leg built by another Rust release is
recorded, but refused with `execution-toolchain`. A host whose environment
or Cargo home changes the build (a `CARGO_TARGET_…_LINKER`, a
`CARGO_PROFILE_…` variable, a `[target]` table in `~/.cargo/config.toml`)
withholds the build settings, and the leg is declined with "the remote
established no build settings". See
[Observing the execution](../../evidence-client/docs/recording.md#observing-the-execution)
for every rule.

### An archive WSL2 run

`wsl2-ubuntu` is archive-only: CI runs only a verified archive that
`ubuntu-latest` built, so only an archive run can satisfy its cell. Archive is
the default mode.

```sh
just cross-check biscuit-hash --os wsl
```

```text
mode: archive — planned keys:
  wsl      <key> produced on ubuntu-latest, consumed as wsl2-ubuntu

== wsl (build-wsl, archive <key> from ubuntu-latest) ==
capture: cells biscuit-hash/wsl2-ubuntu/L1
capture: mode archive
capture: reusable
…
cross-check: published a passing wsl2-ubuntu observation for biscuit-hash at 1a2b3c4d5.
```

The attempt proof records archive mode, the archive's build key and SHA-256,
and the `verified` verdict; a leg without a verified archive is declined. A
native run on the same host is announced as smoke before it starts and is
never published:

```sh
just cross-check biscuit-hash --os wsl --mode native
```

```text
mode: native — the native recipes with the default features:
  wsl      smoke: wsl2-ubuntu runs only a verified archive

== wsl (build-wsl, native, smoke: wsl2-ubuntu runs only a verified archive) ==
capture: smoke: native-on-archive-only: biscuit-hash/wsl2-ubuntu/L1 runs only a verified archive, and this run is native
…
cross-check: publishing no wsl2-ubuntu observation - the run was smoke and proves nothing: native-on-archive-only: …
```

The tests still run, so the leg is useful feedback, but nothing reusable is
recorded. A WSL2 result never stands in for native Windows, nor the reverse.

### Seeding with only the inbox

`just ci-seed` proves the Windows and WSL2 Level 1 cells of a `main` revision
by running one cross-check leg per package that still owes a cell, so the
push or re-check that follows on `main` reuses the proof instead of running
it on hosted runners (see
[the post-merge queue](../topics/ci-cd.md#the-post-merge-queue)). Verifying a
pass needs read access to the bucket. On a host without that reader
(no `EVIDENCE_R2_*` variable and no
`~/.rusty-biscuit/evidence-client/config.json`), the legs can submit to the
inbox but nothing on the host can verify them:

```sh
git switch --detach origin/main
just ci-seed --os windows
```

```text
evidence generations: active (enabled): …
warning: no bucket reader is configured on this host: legs submit to the inbox only, nothing they publish can be verified here, and every owed cell stays unproved
…
  inbox-only  biscuit-hash/windows-latest/L1 …  submitted to the inbox at most; no bucket reader is configured here, so nothing verifies it and the cell stays unproved
…
1 cell(s) remain unproved:
  biscuit-hash/windows-latest/L1  (inbox-only)
```

The command exits `1` while any requested cell is unproved; gates other than
L1, and L1 cells the plan also attaches companion suites to (the seed
proves the Rust suite alone), are listed as `unsupported`, and governed gaps are
counted apart. The
submissions stay in the inbox, where protected ingestion and any reader with
bucket access can verify them. Running the command again from a host with a
bucket reader reuses whatever was verified meanwhile.

### A dirty tree is a smoke run

A run that cannot be tied to a committed tree still runs its tests but records
nothing reusable. A push from a checkout with uncommitted changes replans
from the working tree, runs the gates there, and then prints:

```text
No validation receipt: the checkout had uncommitted changes when the push started, so the run is not this tree's.
```

A standalone `just ci-local` earns reuse only as the pre-push hook's own
validation of the branch's head. On a clean, committed branch with an
`origin` remote, a bare `just ci-local` hands itself to the hook with the
update line `git push origin <branch>` would send, so the run uses the hook's
review, private worktree, `target/ci-push` cache, and recorder, and the
activation decides whether anything is written (`refused` writes nothing):

```text
Evidence: reusable: validating 1a2b3c4d5 on my-branch exactly as its push would
```

Anything else is smoke, runs in this checkout, records nothing, and says why:

```text
Evidence: none (smoke): the checkout has uncommitted or untracked changes, so no commit is the tree under test; this run reads this checkout and records nothing
```

The reasons are `--smoke`, `--dry-run` or `--plan`, `--plan-in` (a supplied
plan is not the one the push's review resolves), package selectors or
`--all`, a narrowing flag (`--lint-only`, `--test-only`, `--scope-out`,
`--plan-out`, `--constraints`), `--base`, a dirty checkout, a detached
HEAD, no `.githooks/pre-push`, and no `origin` remote.

What the hook's run records goes beyond test cells. Each lint and check it
runs is recorded as a command observation whose run is the capture session
(`local:capture`, never a CI workflow), built as CI builds it (`dev`, and
for lint `-D warnings`). Each planned companion suite of an executed cell
runs too, and its outcome is part of the cell's proof. A cell whose
companion suite did not run or did not pass here stays unproved, and CI
runs it. A lint is the exception: if Clippy passed and a companion suite did
not, CI runs only that suite.

Commit, then run `just ci-local` or push (or rerun `just cross-check`) to
produce evidence CI can reuse.

### A failed submission and its retry

When a pending bundle cannot be pushed to the inbox (for example, the
network drops), the attempt and its proof stay on the host and nothing is
reported as published. The hook says the bundle was retained and that the
inbox submission failed, and CI runs those cells itself; a rig leg prints
"cross-check: recorded a passing … observation for biscuit-hash locally; it
could not be pushed (…)" and its publisher exits `4`. The gates' result is
unchanged either way.

The bundle stays under `$BISCUIT_CI_EVIDENCE_DIR/pending-upload/rb/<bundle id>/`.
Retry it explicitly by its ID, the last component of the path the hook
printed:

```sh
python3 scripts/ci/evidence_client.py exec -- inbox submit --bundle <bundle id>
# Submitted refs/heads/evidence/inbox/… at <commit>
```

| State | What it means |
| --- | --- |
| `submitted` | the inbox ref holds this submission; it is not in the evidence store yet |
| `stored` | the ref is gone because a verified ingestion receipt shows the submission was stored |

A submission that was pushed but not yet ingested is only `submitted`.
Readers can still use it from the open inbox (inbox reuse needs a bucket
reader to order it), and protected ingestion makes it `stored`. Submitting
again prepares the same bytes and reaches the same ref, and submitting never
removes the bundle.

A retry succeeds when the earlier push did land (the ref holds this
submission), when nothing was pushed or the remote rejected every push, or
when the evidence store records the ref's earlier lifetime. The bundle keeps
what Git reported about each push. An absent ref that a push created, or
whose push ended without any report from the remote, is refused (exit 7)
unless the evidence store records that lifetime: the client cannot tell a
push that never landed from one that was ingested and whose ref was deleted.
Without that record the bundle is kept, but the cell's evidence has to come
from a new run. Both the pre-push hook and `publish-receipt` print the retry
command, `evidence-client inbox submit --bundle <bundle id>`. See
[submitting: submitted and stored](../../evidence-client/docs/inbox.md#submitting-submitted-and-stored).

### Advisory results during an outage

When an evidence source cannot be read, reuse stops for the cells that depend
on it, and nothing else changes:

- **The inbox cannot be listed in full.** The verifier accepts nothing, keeps
  every durable failure it read, and marks the inbox `unavailable` with
  `read-failed`. The affected cells stay scheduled and execute, and the run
  report's **Evidence coverage (advisory)** section shows the inbox as
  unavailable beside the typed outcomes, failures included.
- **The bucket cannot be reached.** `evidence-client verify` exits `7`; the
  scope job warns that the plan runs unmodified and no cell is reused, writes
  no advisory, and the report's evidence section says it is unavailable with
  `verifier-failed`.
- **The coverage anchors cannot be read.** On a push to `main` or a main
  re-check, a failed `evidence-client anchors read` plans every environment
  in full with the reason `api-failure`; the per-cell verifier still credits
  whatever qualifies. The environments' anchors are unchanged, so the next
  request plans from them again.

In the first two cases every planned cell runs on a hosted runner. The advisory is
reporting only: `ci-reporting` is not in `ci-gate`'s needs, so an outage
never changes what is dispatched or what the merge gate decides. Locally,
the pre-push hook schedules every planned cell when the bucket cannot
answer, and still enforces execution constraints on that plan.
