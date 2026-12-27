---
kind: fix
created: 2026-12-26
status: draft-spec
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: true
reviewed: false
implemented: false
related:
    - 2026-12-25-change-aware-scope
---

# Test once: carry one blast radius from the push through the merge

**The rule: never test the same thing twice, and never test what a change cannot reach.**

## What went wrong

A pull request's plan lists only Linux and macOS work. For Windows and WSL2 it
records "later" and no packages. When the pull request merges, CI therefore
has no list to work from. While results are stored in Git notes, it plans
every package on Windows and WSL2 instead.

Merging #170 showed the cost. Its plan named 22 packages. The merge planned
76 Windows builds and 73 Linux builds (which also serve WSL2). Both build jobs
hit GitHub's three-hour limit, the Linux one after filling its disk, and the
run ended with 123 failed jobs.

## How it should work

```mermaid
flowchart TD
    A[Push from a developer's machine] --> B[Compute the blast radius once, for all four systems]
    B --> C[Test this machine's system]
    C --> D[Push the list and the results]
    D --> E[Pull request: test Linux and macOS entries that have no result]
    E --> F[Merge: test the entries that still have no result]
    F --> G{Passed?}
    G -->|Yes| H[Entry done]
    G -->|No| I[Entry stays open for the next run]
```

1. **One list.** The push computes every `{package, system, test type}` the
   change needs, on all four systems, and saves it beside the results. Which
   tests a change needs is decided by `2026-12-25-change-aware-scope`.
2. **A pass closes an entry.** It does not matter which machine produced it,
   provided the result qualifies for that system. No system is special: GitHub
   skips macOS after a push from a Mac because the Mac already passed. After a
   push from Linux with no macOS result, the pull request runs macOS.
3. **The merge computes nothing.** It reads the list and runs what is open.
4. **Open entries carry over.** A failure, a canceled job, or a run replaced by
   a newer merge leaves its entries open, and the next run on `main` includes them.
5. **`main` can differ from what was tested** when another pull request merged
   first. An entry whose inputs changed as a result reopens; the others stay closed.
6. **No list is an error.** The run stops and says how to create one. It never
   widens to every package. A full run happens only when someone asks for it.
7. **One report.** `just test-evidence` shows this same list.

The list goes in Git notes now and moves to Cloudflare R2 with the results, so
this fix does not wait for R2.

## Done when

- Replaying #170's merge plans Windows and WSL2 work for its 22 packages only,
  and no macOS or repeated Linux work.
- Merging the same change after its Windows results are saved plans no Windows work.
- A failed Windows entry runs again on the next merge, even if that merge does
  not touch the package.
- Two merges in quick succession leave no entry untested.
- A merge with no list fails within minutes and runs no tests.
- A push from Linux plans macOS on the pull request; the same push from a Mac does not.

## Decisions for the author

**1. What should happen to work that is already open on `main`?** Main has had
no complete Windows or WSL2 run since #170, so the first list has to start somewhere.

- *Recommended: start from #170's 22 packages.* About 22 entries per system.
  Older gaps stay unknown until those packages change.
- *Start from every package, once, on your own Windows and WSL2 machines.* Gives
  a full baseline, at the cost of a long run there.

**2. Should a merge rerun full Linux suites after a narrowed pull request?**
`2026-12-25-change-aware-scope` lets a pull request run only the changed tests,
then runs the affected packages' full Linux suites after the merge. That
repeats the narrowed tests.

- *Recommended: keep it, for those packages only.* The full suite has not been
  run at that point, so most of it is not a repeat.
- *Drop it.* Nothing repeats, but a test broken indirectly by a test-only change
  goes unnoticed until the package next changes.

## Not part of this fix

Repeated compilation within one build job, GitHub's full build cache, and disk
use. Much smaller lists should relieve all three; measure again afterward.
