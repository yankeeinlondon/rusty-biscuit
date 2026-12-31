---
kind: fix
created: 2026-12-26
status: implemented
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: true
related:
    - 2026-12-25-change-aware-scope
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
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Test once: carry one blast radius from the push through the merge

**The rule: never test the same thing twice, and never test what a change cannot reach.**

This is the baseline. The report redesign, forecasts, and further CI work wait for it.

## What went wrong

A pull request's plan lists only Linux and macOS work. For Windows and WSL2 it
records "later" and no packages. When the pull request merges, CI therefore
has no list to work from, and plans every package on Windows and WSL2 instead.

Merging #170 showed the cost. Its plan named 22 packages. The merge planned
76 Windows builds and 73 Linux builds (which also serve WSL2). Both build jobs
hit GitHub's three-hour limit, the Linux one after filling its disk, and the
run ended with 123 failed jobs.

## The baseline (author, 2026-12-27)

```mermaid
flowchart TD
    A[Push from any machine] --> B[That machine computes one list of tests]
    B --> C[It runs the list on its own system]
    C --> D[List and results go to Cloudflare]
    D --> E[Pull request: run the list on Linux and macOS, where not already passed]
    E --> F[Merge: run the list on Windows and WSL2, where not already passed]
```

1. **One list, computed once per pushed commit, on the pushing machine.**
   GitHub never computes a list.
2. **The list is the same for every system.** It names packages, test types,
   and, where a change reaches only some tests, which tests. A test a system
   cannot run (for example terminal tests on Windows) stays on the list as a
   known gap for that system.
3. **The list and every result are stored in Cloudflare R2**, where any CI job
   or developer machine can query them by commit. A machine that holds the
   writer key writes directly.
4. **A system whose list has passed is complete.** GitHub runs nothing on it,
   on the pull request or after the merge.
5. **The pull request completes Linux and macOS. The merge completes Windows
   and WSL2.** Each runs only what has not passed.
6. **Work that did not pass stays open.** A failure, a canceled job, or a run
   replaced by a newer merge leaves its entries for the next run on `main`.
7. **`main` can differ from what was tested** when another pull request merged
   first. An entry whose inputs changed as a result reopens; the others stay closed.
8. **No list is an error.** The run stops within minutes and says how to create
   one. It never widens to every package. A full run happens only when someone
   asks for it.
9. **`just test-evidence` shows this same list.**

### Chained evidence (next, and the design must allow it)

Push a commit from a Mac without opening a pull request. Check out that commit
on a Windows machine, run the same list there, and add the Windows results to
it. Repeat for any other system. When the pull request opens, GitHub runs only
the systems nobody has completed; if all four are complete, it runs no tests.

The second machine reads the stored list. It never computes its own.

## What this overrides

`2026-12-25-change-aware-scope` runs selected tests on the pull request and the
affected packages' full Linux, Windows, and WSL2 suites after the merge. That
gives systems different lists and tests Linux twice, so the restoration is
removed (`reduced_packages`, `lint_packages`, and the unnarrowed deferred
cells). How it selects tests, and its rule to widen when unsure, stay.

The cost: a test that a test-only change breaks indirectly, and that the
search misses, is found only when its package next changes.

## Where the code stands

| Baseline | Today |
| --- | --- |
| One list | A pull request's plan covers two systems. CI computes it again on the pull request and again after the merge |
| Same list everywhere | Windows and WSL2 get whole suites where Linux and macOS get selected tests. Lint, compile checks, and tests that read a changed document are planned on Linux only |
| Stored in Cloudflare | Results are in Git notes. The bucket works but is empty and switched off, and GitHub's R2 jobs have never run |
| A passed system is complete | True for macOS. Linux reruns partly after a narrowed pull request |
| Merge runs only what is open | Plans 76 packages on Windows and 74 on WSL2 whatever the change |

Before Cloudflare can be used:

- Recording rejects a normal push from a Mac, because the push also contains
  results that are not on the plan (`evidence-client/lib/src/recording.rs`).
- Looking up results makes 704 requests in sequence, about 40 seconds. Listing
  first and fetching only matches in parallel needs about 50.
- GitHub lacks the read-only keys (`EVIDENCE_R2_READ_*`).
- Today only a protected GitHub job may write to the bucket; developers submit
  through Git. Rule 3 needs the direct write.
- CI installs the storage client only from a published release, and there is
  none. Its first release needs passing Windows and WSL2 runs, which need this
  fix. Until a release exists, CI should build the client from the checkout, as
  it already does for the planner.
- `.github/ci/evidence-authority.json` on `main` must change from `notes` to
  `r2`. The author approved this in advance on 2026-12-27.

## Done when

- Replaying #170 gives one list of 22 packages for all four systems, and its
  merge runs only that list, on Windows and WSL2 only.
- `claudine-gen`'s one-test change runs that one test on each system, and
  nothing of `claudine-gen`'s unit suite runs after Linux and macOS have passed it.
- A merge whose Windows results are already stored starts no Windows job.
- A push from Linux runs macOS on the pull request; the same push from a Mac does not.
- A failed Windows entry runs again on the next merge, even if that merge does
  not touch the package, and two merges in quick succession leave nothing untested.
- A merge with no list fails within minutes and runs no tests.
- Results added from a second machine to a pushed commit stop GitHub from
  testing that system.

## Decisions (author, 2026-12-27)

1. **The list includes lint, compile checks, and tests that only read a
   document, on macOS, Linux, and Windows.** WSL2 takes Linux's lint and compile
   answers, because it builds the same code and its CI guest has no compiler.
   One lint cannot stand in for all: only 10 of 86 packages compile the same
   code on macOS and Linux (measured 2026-12-26 with the `lint-portability`
   command, which Phase 1 removed).
2. **`main`'s first list of open work is #170's 22 packages**, on Windows and
   WSL2. Older gaps stay unknown until those packages change.

## Not part of this fix

Repeated compilation within one build job, GitHub's full build cache, and disk
use. Much smaller lists should relieve all three; measure again afterward.
