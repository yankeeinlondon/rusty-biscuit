---
kind: plan
phase: 1
total-phases: 6
created: 2026-12-30
status: planned
spec: 2026-12-30-keyless-hosts/spec.md
packages:
    - evidence-client
    - evidence-client-cli
    - ci-planner
    - ci-planner-cli
    - repo-deps
    - test-toolkit
---

# Plan: keyless hosts

Three pull requests, each leaving `main` working:

| Pull request | Phases | What it gives |
| --- | --- | --- |
| A | 1 to 3 | Pushes work without a key, fork pull requests can pass, and merges no longer need `just store-list` |
| B | 4 and 5 | Local results count again without a key |
| C | 6 | No developer machine can use a key, and the old keys are revoked |

After A merges, a machine without the key can push, but CI repeats its tests.
B removes that repetition. A machine with the key keeps storing results directly
until B.

**Pull request A can be pushed without a key.** A pull request runs its own copy
of `ci.yml`, so A plans itself, and the run after its merge uses the new jobs. Push
it with `--no-verify` if the machine has no key: the old hook is what A replaces.
Run the local tests by hand first, because that push skips them.

## What only the author can do

| When | Action |
| --- | --- |
| Before Phase 4 | Create the GitHub ruleset for `evidence/inbox/**` that restricts creation, updates, and deletion, with administrators and the cleanup identity allowed |
| Before Phase 4 | Add `EVIDENCE_INBOX_ACK_TOKEN` to the `evidence-operator` environment |
| Phase 6 | Create new bucket keys, replace the GitHub secrets, and revoke the old keys |
| Each pull request | Approve the merge |

## Phase 1: a push needs no key

_Owner: `scripts/ci-push`._

- Classify every update before reading the authority or the bucket: starts a run,
  matches no run, lookup unavailable, or ignored (deletion, tag, inbox branch).
- In `auto`, skip planning, constraints, and evidence for an update that matches no
  run. Return before `Bucket::read`, so nothing is contacted.
- Always review `main`, even without `gh`. When `gh` fails, warn and skip only the
  unknown pull request contexts (`list_pull_requests` in `review.rs`).
- Turn "cannot read or store the list" and "cannot store results" into warnings
  when no key exists or the bucket cannot answer. A failed test, an unmet
  constraint, a failed plan, and an interruption still block.
- Keep `strict`, `warn`, `scope-only`, and the area override as they are.
- Update `scripts/ci-push/tests/` (`lists.rs`, `orchestration.rs`, `bucket.rs`) and
  the integration tests in `scripts/ci-push/integration/push.rs`.

**Proof:** with no key, no `gh`, and an unreachable bucket, a real push to a
temporary repository goes out, and the fake services record no evidence call. A
push mixing a feature branch with `main` still reviews `main`.

## Phase 2: a pull request plans itself

_Owner: `.github/workflows/ci.yml`, `scripts/ci/start-list.sh`._

- In `scope`, compute the list from the event's head and its merge base with the
  event's target commit, using `diff_scope.py` and
  `ci-planner select --all-environments`, as `store-list.sh` does today.
- Start its pull request entries with `ci-planner start --list`. Remove
  `plan fetch` from the pull request path. Fetch enough history for the merge base,
  and fail when there is none.
- Run the planner in a job with no secrets. Move `verify`, which needs the read
  key, to a separate job that treats the plan as data. Skip that job for forks.
- If verifying or applying results fails, use the plan without credit. The jobs that
  follow must all read one final plan.
- Plan and run without credit when the authority is `paused` or unreadable.
- Extend `tools/test-toolkit/tests/ci_workflow_contracts.rs` and
  `scripts/ci/test_start_list.py`. An empty plan passes; a failed plan does not.

**Proof:** replay a recent merged pull request. The computed list has the same
entries as its stored one. Then run it with every secret empty.

## Phase 3: a merge prepares its own lists

_Owner: `evidence-client`, `ci-planner`, `.github/workflows/ci.yml`._

1. **Storage.** Add a create-only namespace for landed lists, keyed by the commit of
   `main`, in `keys.rs`, `storage/plans.rs`, `plan_publication.rs`, and
   `retention/plans.rs`. Accept identical bytes and refuse different ones. Keep
   "absent" distinct from "unreadable": `plan fetch` exits 7 for both today.
2. **Discovery.** Split the walk in `open_work.rs` (`landings`, `landed`) so that it
   can report each landing with its `before` commit and whether its list exists.
   Add a read-only `open-work missing` command. `read` and `advance` then use the
   landed lists.
3. **Planning.** For each missing list, plan `before..landed commit` on the landed
   tree. The planner refuses a tree that declares other companion suites than its
   own registry, so build the planner from the landed commit when that happens.
4. **Jobs.** Four jobs in order, on separate runners:

   ```mermaid
   flowchart LR
       Find[find missing lists<br/>read key] --> Plan[plan them<br/>no secrets]
       Plan --> Store[validate and store<br/>writer key, no Cargo on the tree]
       Store --> Advance[recover results, then advance<br/>writer key]
       Advance --> Scope[scope: start open work<br/>read key]
   ```

   `scope` must require success here. Today `promote` is ordering only.
5. **Backfill.** The first run stores lists for every landing still open. Closed
   history is not replanned.
6. **Retention.** Keep `ci-resolved-plan-<attempt>` for 90 days, and leave
   `ci-scope` at 3. Pull request runs name the plan `ci-resolved-plan` today, so
   change the producers and the readers in `hosted.rs` together.
7. Stop the hook and `just store-list` from storing lists. Remove both.

**Proof:** fixtures for a merge commit, a squash, a grouped rebase, a conflict
resolution, a direct push of several commits, and two merges in quick succession. A
failed store starts no tests and advances nothing, and a recheck then finishes the
work. A contract test proves that no job with the writer key runs the planner or
Cargo on a landed tree.

**After A merges:** watch that run. It must prepare A's own list and any other still
open, and start nothing else. Then open one pull request from a real fork.

## Phase 4: prove the inbox

_Owner: `evidence-client`. Needs the author's setup above._

- Submit one real bundle of a commit already on `main` with
  `evidence-client inbox submit`. Follow it through verification, ingestion,
  read-back, and deletion.
- Confirm that a pull request run credits an inbox result before it is ingested.
- Confirm that the hook's bundles pass the public filter. Many real ones must be
  tried: one that needs private bytes is refused.
- Add the protected recovery workflow. It takes a submission ID and reports
  `stored`, `refused`, or `unknown`. The logic exists as
  `submit_saved_with_recovery` and `closed_disposition`; today it needs a bucket
  key on the machine.

**Stop here if the inbox cannot be proven.** A still stands without it, and the
cost is repeated tests.

## Phase 5: local results travel through the inbox

_Owner: `scripts/ci-push`, `scripts/cross-check.sh`, `scripts/ci/open-entries.sh`._

- In `evidence.rs`, replace the bucket write in `deliver` with an inbox submission.
  A failed send is a warning, and the bundle stays queued.
- Before sending, check that the remote is this repository and that the signed-in
  account is an administrator. Otherwise keep the results locally and say so.
- Detect a dry run from the parent `git push` command line, on each system. When it
  cannot be read, queue the bundle.
- Let the inner push of an inbox branch pass through the hook without starting
  another one.
- On the next eligible push, send queued bundles oldest first, within a time limit.
  Skip any whose commit this repository does not contain.
- Send the rigs' results the same way (`cross-check.sh`, `publish-receipt`).
- Give `just ci-seed` its work from the `ci-resolved-plan-<attempt>` artifact of the
  `main` run for the exact commit, instead of from the bucket.

**Proof:** from this keyless Linux machine, push to an open pull request. Its run
skips the Linux tests that passed here. Repeat from macOS and Windows. Test a dry
run, a rejected push, a failed send followed by a retry, and a non-administrator.

## Phase 6: remove host keys

_Owner: `evidence-client`, then the author._

- Remove `config.json` and `writer.env` support from `config.rs` (`load`,
  `direct_writer`, `from_writer_file`), and `store_directly` from `pending.rs`.
- Stop local commands from reading `EVIDENCE_R2_*` in either form. Protected jobs
  pass their configuration explicitly. The callers are `support.rs` and `inbox.rs`
  in the client's CLI, and `host.rs` in `scripts/ci-push`.
- Route `publish-receipt` and `publish-bundle` to the inbox, and remove host
  `plan publish`.
- Move `open-work start-at` to a protected manual workflow.
- The author replaces and revokes the keys. Then delete stale files on each machine.

**Proof:** with old key files and variables present, every local command ignores
them, and none contacts the bucket. The old keys no longer work.

## Checks for every phase

- `just test` and `just lint` for each changed package. The hook, `cross-check.sh`,
  and `open-entries.sh` are also tested on macOS, native Windows, and WSL2.
- The documents the spec lists change in the same pull request as the behavior. A
  changes the CI invariants in `CLAUDE.md`.

## Risks

- **Planning on GitHub takes time.** No planner release exists, so each run builds
  the planner first. Pull requests already do this today. Measure it in Phase 2.
- **The inbox has never carried this load.** One reader may inspect 100 branches per
  request, and cleanup must keep up. Phase 4 comes before anything depends on it.
- **A wrong landed list hides work.** A list that is too small leaves a test unrun
  without an error. Phase 3 compares its lists with the ones hosts stored.
- **Dry-run detection may not work everywhere.** The fallback is to queue, which
  costs a repeated test but publishes nothing.
