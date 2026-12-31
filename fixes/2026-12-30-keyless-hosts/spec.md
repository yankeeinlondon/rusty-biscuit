---
kind: fix
created: 2026-12-30
status: draft-spec
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-12-26-test-once
    - 2026-11-13-r2-evidence
    - 2026-12-30-contributor-process
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    implemented: boolean -> indicates whether this spec's plan has been implemented
---

# Keyless hosts: only GitHub holds the Cloudflare keys

**The rule: no developer machine holds a Cloudflare R2 key. GitHub's secrets hold
the only copies, and a missing result costs time, never a push.**

## Terms

- **Bucket**: the private Cloudflare R2 store of test results.
- **List**: the tests one commit needs.
- **Bundle**: one run's results, saved on the machine that ran them.
- **Inbox**: `evidence/inbox/<id>` branches in this repository. A machine pushes a
  bundle there with its ordinary Git login, and a protected GitHub job copies it
  to the bucket ([inbox.md](../../evidence-client/docs/inbox.md)).

## What went wrong

`2026-12-26-test-once` made every pushing machine write to the bucket, so each one
needs a hand-copied key.

| Who | What happens today | How it was established |
| --- | --- | --- |
| A machine without the key pushing any branch here | The hook refuses the push, even when no CI run would start | Observed 2026-12-30 |
| A push to any GitHub remote without a working `gh` | The hook refuses the push | Code: `scripts/ci-push/review.rs` |
| A pull request from a fork | CI fails before any test: it has no list, and GitHub gives forks no secrets | Code: `scripts/ci/start-list.sh` |
| `main`, after that pull request merges | The run fails until someone runs `just store-list` | Code: `landed` in `evidence-client/lib/src/open_work.rs` |

## How it works afterward

```mermaid
flowchart TD
    Push[git push] --> Starts{starts a CI run?}
    Starts -->|no| Out[push goes out]
    Starts -->|yes| Local[run local tests]
    Local -->|fail| Stop[push refused]
    Local -->|pass| Send[send results to the inbox]
    Send -->|sent, or saved for later| Out2[push goes out]
    Out2 --> PR[pull request run: GitHub computes the list]
    PR --> Reuse[skip what the inbox or bucket proves, run the rest]
    Reuse --> Copy[protected job copies results to the bucket]
    Copy --> Merge[merge: run what is still open on Windows, WSL2, and Linux]
```

### 1. GitHub computes the list

- A pull request run computes its list from the head commit and its merge base
  with the target branch. It needs no secret, so forks work the same way.
- The list names only what the change reaches. `mode: full` stays the only way to
  test everything.
- After a merge, a job on `main` computes and stores the list of each landed
  change that has none, before open work is read. Storing stays create-only.
- **The step that holds the writer key never runs the planner or Cargo on the
  landed tree.** Cargo reads configuration from the tree, which can name programs
  to run. Compute without credentials, then validate and store separately.
- A machine still computes the list for itself, to know what to run locally. It is
  never stored. Results are matched per test and input, not by list.

### 2. Local results travel through the inbox

- After its local tests, the hook sends the bundle to the inbox instead of the
  bucket. `just cross-check` and `just ci-seed` do the same.
- A pull request run can use an inbox result before it reaches the bucket.
- Only a repository administrator's results ever count (author, 2026-12-30), because
  local results can be faked and CI can repeat them. The hook does not try to send anyone else's, and CI runs those tests itself.
- Inbox content is public. The existing filter already strips output, paths, and
  host details, and refuses what it cannot strip.
- Testing one commit on several machines still works: each sends its own results
  for that commit.

**The inbox does not work today.** Its reader requires a GitHub rule restricting
who may create, update, and delete these branches. On 2026-12-30 the repository's
only ruleset covered the default branch, and the newest 100 branch creations held
no inbox branch. The cleanup job also lacks `EVIDENCE_INBOX_ACK_TOKEN`. Both need
the author, and the route must be proven before anything depends on it.

### 3. The hook

A push **starts a CI run** when it updates `main` or a branch with an open pull
request.

| Push | What can stop it |
| --- | --- |
| Starts no CI run | nothing: no tests, results, or constraint checks are required |
| Starts a CI run | a failed local test, or an unsatisfied execution constraint |

- An explicit `RUSTY_BISCUIT_PRE_PUSH=strict` still runs the tests and obeys them.
- When `gh` is missing or signed out, the hook cannot see pull requests. It warns
  and treats the push as one that starts no CI run.
- The hook never contacts the bucket.

### 4. When something is unreachable

| Situation | The push | The pull request run | Are results lost? |
| --- | --- | --- | --- |
| Cloudflare is down when you push | unaffected | runs every test on its list unless the inbox proves it | No. The inbox branch waits until a later run copies it |
| GitHub refuses or misses the inbox send | goes out if GitHub accepts it | runs those tests itself | No. The bundle stays on the machine and is sent again |
| Cloudflare is down when a pull request run finishes | – | its pass or fail stands | No, within 90 days. See below |
| Cloudflare is down when `main` runs | – | – | No. The run fails and starts nothing; a rerun works out again what is open |
| Evidence is `paused` (our switch, not an outage) | unaffected | computes its list and runs all of it | Bundles are kept and not sent |
| A fork's run | – | runs every test on its list | Its results are never imported, so `main` runs its share again |

**Local results.** The hook saves each bundle under
`$BISCUIT_CI_EVIDENCE_DIR/pending-upload/rb/<bundle id>/` before sending it, as it
does today, and nothing expires it. What changes is the retry: the next push sends
every waiting bundle first, and `evidence-client inbox submit --bundle <id>` sends
one by hand. A result still counts if the tested inputs are unchanged. It is lost
only if that directory is deleted.

**CI results.** GitHub keeps each run's results for 90 days. The next run on `main`
imports the 20 newest runs, and `evidence-ingest.yml` can replay any one by its ID.
An import also needs the run's plan, which is kept for only **3 days**, so today
that is the real limit. Keep the plan for 90 days as well.

### 5. Remove the host key

Remove `writer.env`, `config::direct_writer`, `publish-receipt`'s and
`publish-bundle`'s direct writes, `plan publish` from a host, and `just store-list`.
`open-work start-at` becomes a protected manual workflow. Then replace the bucket's
writer key, because copies of the current one exist on developer machines.

## Order

1. Set up the inbox and prove it with one real submission.
2. Compute lists on GitHub, for pull requests and after merges.
3. Keep plans for 90 days.
4. Change the hook.
5. Remove the host key and replace it.

The hook cannot change earlier: until step 2 is on `main`, a pull request without a
stored list fails.

## What this overrides

In `2026-12-26-test-once`: the pushing machine no longer computes the stored list,
developer machines no longer write to the bucket, and a missing list is no longer
an error. Its other rules stand, above all that a proven test is not run again.

The cost is that the planner runs on GitHub for every pull request, and that a
local result takes a public detour through GitHub.

## Done when

- With no key and no `EVIDENCE_R2_*` variables, a push that starts no CI run goes
  out, including with `gh` absent and with Cloudflare unreachable.
- A push from an administrator's machine makes the pull request run skip what that
  machine proved, with no key on the machine.
- A failed local test still refuses a push to a branch with an open pull request.
- A failed send leaves a bundle that the next push sends, and it is then credited.
- A real fork pull request runs exactly the packages its change reaches on Linux
  and macOS, and `ci-gate` can pass.
- Merging it starts its Windows and WSL2 tests with no manual step.
- A run whose import failed is imported 4 or more days later.
- A workflow contract test proves that no step holding the writer key runs the
  planner or Cargo on a landed tree.
- No code path on a developer machine reads a bucket credential.
- The hook is tested on Linux, macOS, native Windows, and WSL2.

## Documents to update with the code

- `CLAUDE.md`, CI Invariants
- `docs/topics/ci-cd.md`, `docs/cicd/evidence.md`, `docs/cicd/evidence-ingestion.md`
- `evidence-client/docs/`: `inbox.md`, `open-work.md`, `recording.md`, `storage.md`,
  `cli.md`
- `.github/ci/README.md` and `.claude/skills/rust-devops/ci-cd.md`
