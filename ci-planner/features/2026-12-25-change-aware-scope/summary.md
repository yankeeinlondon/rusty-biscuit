---
spec: 2026-12-25-change-aware-scope/spec.md
created: "2026-12-27T09:28:24-08:00"
written-by: claude/opus
---

# Summary: change-aware CI scope

## What was built

A pull request that changes only Rust test code now runs just the tests that
use the change, plus Linux lint. It compiles no dependents. When the search
cannot account for an edit, the plan widens to the whole test binary, tier or
package and says why. The push that merges the pull request restores the full
Linux work that was skipped.

- **Reuse.** Editing one package's tests no longer invalidates another
  package's earlier results. Comments and descriptions in shared Just files
  invalidate nothing.
- **Lint.** A lint run before a push can satisfy the pull request's Linux lint
  cell. A Mac or Windows lint counts only if the package compiles the same code
  on both systems; `just lint-portability` lists those packages.
- **Just files and scripts.** Editing a Just file runs only the tests whose
  recipes changed. `scripts/sync-recipe.sh` gets one syntax check.
- **Shipped code** keeps its normal checks. The run report also shows, for
  information only, which tests a smaller selection would have run.

The spec's example branch went from 29 executing cells to **21** (the estimate
was 22). The extra saving is a `biscuit-icon-cli` test that moved into
`test-toolkit`.

**Packages changed:** `ci-planner`, `evidence-client` (each with its CLI),
`tree-hugger`, `repo-deps` (pre-push hook and run report), `test-toolkit`,
`claudine`, `biscuit-icon-cli` (one test moved out) and
`@rusty-biscuit/evidence-store`. The CI workflows and `scripts/ci` changed too.

## Departures from the spec

The first three are in the `decisions-for-review` list of
`implementation-log.md`. The reviews accepted all of these.

- **Unknown ownership widens less than the spec says.** The spec widens to
  every *possible* consumer. The planner widens only to packages with a known
  route to the file; otherwise one `claudine` edit would have run about five
  unrelated packages in full.
- **`claudine` embeds its schemas as data, not generated Rust.** The spec did
  not ask for this. Without it, the example still planned a compile check the
  spec forbids.
- **Python no longer computes input identities.** The spec asks for a Python
  reader and a Rust reader that agree byte for byte. Python now asks the
  planner, so there is one implementation (also plan rule 2).
- **Lint portability does not read registry crates' source.** It compares
  their locked version and features. A crate that differs by system could hide
  a warning until the post-merge Linux lint (plan, "Items for the review").
- **A shipped include whose path is fully computed selects nothing** and prints
  a diagnostic. Counting it would select four packages for every README edit in
  them (review 1, repair ledger).

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 6 high (below) | All fixed in about 4 h 36 min. Of 141 cases checked, 109 needed a fix and 32 were already correct |
| 2 | codex/gpt-6.1-sol | None | Production ready |

Review 1 found:

1. On pushes and manual runs, `ci-planner` missed other packages that compile
   a changed file, and on every event it missed some embedded files.
2. A test binary lost its L1, L2 or browser run when a macro wrote those tests.
3. A helper named only in an attribute, such as
   `#[serde(default = "helper")]`, was missed if another test called it
   directly.
4. The pre-push hook discarded a lint result when no test ran beside it.
5. The merging push skipped Linux lint for packages whose Mac lint had been
   refused.
6. The run report never showed the proposed test selection.

It took **two reviews** and one repair to reach production ready. The author
did not have to rule on anything.

## Lessons learned

### 1. Known gaps were logged as limits instead of fixed

**What happened.** The implementation log already described five of the six
findings (all but the report). One entry quoted the spec's acceptance table and
then explained why the code did something else. Another said the attribute gap
was "noticed, not tested". The implementer was following
`prompts/_implement/implement-plan.md`, which says to decide, record the choice
and continue.

**What worked.** Review 1 treated each entry as a claim to test, and the repair
fixed them all.

**Prevention.** In `prompts/_implement/implement-plan.md`, allow
`decisions-for-review` only for choices the spec leaves open. In the final
phase, require each logged limit to be checked against the spec: if it breaks a
requirement or can drop a required check, fix it before setting
`implemented: true`.

### 2. "Found nothing" was treated as "there is nothing"

**What happened.** This caused the macro and attribute findings. The planner
dropped a tier because it saw no test there. The search reported a complete
answer because it had found one caller. The plan's only safeguard was to widen
when *no* test was found, so a partial answer passed as a full one.

**What worked.** `tree-hugger` now reports text that may name a helper, and
`ci-planner` reads macros for tests they may write. Either one widens the
selection. The cost is small: about 10 of 3,730 helpers now widen.

**Prevention.** In `prompts/plan.md`, require any plan that lets a search skip
work to list the forms the search cannot see and what happens for each. Its
tests must pair every unseen form with a visible match, because the
nothing-found case was already safe.

### 3. A new analysis was added beside the old one

**What happened.** This caused the missed-consumer finding. The new index of
what compiles each file was correct, but the planner consulted it only when a
pull request could be narrowed. Everything else used the older scanner, which
does not follow `include!` and reads `any(test, unix)` as test-only. The plan
had said to leave that scanner alone.

**What worked.** The index now decides ownership on every event. Only the
*smaller test selection* is limited to pull requests.

**Prevention.** In `prompts/plan.md`, require a plan that adds a second way to
answer an existing question to list every caller of the first and either move
it or justify leaving it. Tests should run each case on every event type.

### 4. The plan contradicted itself and nobody caught it

**What happened.** This caused the post-merge lint finding. One plan rule
restored lint only for *credited* packages; a task in the same phase required
it for *refused* ones too. The code followed the rule, and a test locked in the
wrong result. The plan's frontmatter records no plan review.

**What worked.** The run receipt gained a second list for packages that owe
only a Linux lint.

**Prevention.** Run `prompts/_reviews/review-plan.md` on plans of this size, and
add a check to it: trace each acceptance row to the rule that implements it and
confirm they agree.

### 5. Tests stopped before the result a person sees

**What happened.** This caused the lint-recording and report findings. The
hook's lint tests recorded a test run beside the lint, so none showed that lint
alone was lost. The
report tests checked how failures were classified, not whether the selection
the spec lists was printed.

**What worked.** The repair tested lint alone, passing and failing, under all
three evidence modes, and tested the report with passing, failing and missing
results.

**Prevention.** Add two rules to the `rust-testing` skill: when a feature
handles two independent things, test each alone; when a spec lists what a
report must contain, assert each item in the rendered output.

### 6. The same machine problems recurred in phase after phase

**What happened.** A stray `C:\Cargo.toml` failed the same five `repo-deps`
tests on Windows in five phases. The WSL2 disk filled in six. Each phase worked
around both again.

**What worked.** The repair removed an unnecessary assertion in
`scripts/drift.rs`. The WSL2 disk is still nearly full.

**Prevention.** In `prompts/_os.md`, say that a machine problem seen in a second
phase must be fixed or passed on in `message-to-agent`. `just cross-check`
already refuses a Windows host that is short of disk space; give WSL2 the same
check.

## Follow-up work

**Before or at merge**

- **Commit the repair.** The review 1 fixes and both reviews are uncommitted.
- **Watch the first hosted runs.** No hosted run has used this code, and no real
  Mac lint has been credited yet.
- **Finish WSL2.** Free space on `build-wsl` (`~/coding/ergonomic-phase7` holds
  109 GB and has commits that exist nowhere else), then run `just cross-check
  biscuit-icon-cli --os wsl` and the same for `claudine`. Smaller runs passed
  in Phase 6.
- **Planner pin.** When `main` first pins a planner release, it must support
  `--candidate-out`, or the report loses its comparison.

**Worth scheduling**

- **Let more packages use Mac lint.** Only 10 of 86 qualify. One
  `cfg!(target_os = "macos")` in `biscuit-file` is the first obstacle for 25
  others, though some may have further ones.
- **Reconsider the second lint for refused packages.** The spec requires it, so
  it was built. It means most changed packages lint on Linux in the pull
  request and again after the merge, on identical code.
- **Let more packages narrow.** `ci-planner`, `playa`, `renderable`,
  `schematic-gen` and `git-wt-cli` never do, because generated code or macros
  hide what their shipped code compiles.
- **Decide whether the shipped-code proposal earns its cost.** It adds about 20
  seconds to the scope job. In the one measured change (153 files) it proposed
  the whole L1 tier for all five packages, saving nothing.
- **Prove narrowed cells before a merge.** `just ci-seed` and `just
  cross-check` cannot do this for Windows and WSL2, because they plan the whole
  workspace.

**Small cleanups**

- Remove the unused `evidence-client reuse check` and `reuse record` commands.
- Fix `just fixtures-check` in `evidence-client`: five saved parity files no
  longer match the Python output. It failed the same way in Phase 1.
- Speed up the `ci-planner` test
  `every_declared_source_input_is_spelled_by_a_declarer_l1_test`: 16 s on
  Windows after two attempts.
