---
kind: feature
created: 2026-12-25
status: draft-spec
area: ci-planner
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-11-06-rust-ci-planner
    - 2026-12-04-blast-radius
    - 2026-12-04-runnable-test-dependents
---

# Change-aware CI scope: plan from what a change can affect

## Why this exists

The planner decides what a change needs from file suffixes. A changed `.rs`
or `.sh` file is "source", and source selects its whole package: lint, every
test tier, and a compile check of the packages that depend on it. The planner
does not ask whether the file is part of anything that ships.

The branch `fix/schematic-improvements` (`58534ef5a..23bf50dd0`) shows the
cost. It changes test code, justfiles, prompts, specs, and one helper script.
No shipped library or binary changes. Merged onto `feat/fuzz-infra-release`
and planned as a pull request, it gets 32 cells: 29 to execute and 3 accepted
gaps. A *cell* is one `{package, environment, gate}` unit of CI work.

| What changed | What it selected | Why that is too much |
| --- | --- | --- |
| Tests in `claudine`, `claudine-cli`, `claudine-gen`, `darkmatter` | Every gate of all four, plus a compile check of 9 dependents | No dependent compiles another package's tests |
| `scripts/sync-recipe.sh` | Every `repo-deps` gate | No test runs or reads that script |
| `tools/test-audit/justfile`, `just/distribution.just` | Every gate of `test-toolkit` and of `repo-deps` | The distribution edits are only comments, groups, and descriptions |

The same branch also changes the *gate-input identity* of every package. That
identity is the digest that lets an earlier pass be reused, so all evidence
recorded before the change stops qualifying. The cause is a `[private]`
attribute on a module, and an import and color variables removed from
`just/review.just`.

## Decisions

The author agreed to these on 2026-12-25.

1. **Test-only changes are narrowed first.** A pull request may merge on the
   tests its test-code change reaches. The full suites run on `main`.
2. **Source changes are only observed for now.** The planner records what it
   would have selected and still runs the full package. Relying on that
   selection for source is a later decision by the author, made from the
   recorded data ([R6](#r6-observe-source-changes-before-relying-on-them)).
3. **Lint runs only on Linux, and not at all when a local pass proves it.**
4. **Reached tests are candidates, not proof.** Whatever the analysis cannot
   settle falls back to today's scope.

## Requirements

### R1: Classify a file by the targets that contain it

For each changed Rust file, the planner finds every Cargo target that compiles
or embeds it. It follows `mod`, `#[path]`, `include!`, `include_str!`, and
`include_bytes!` from each target's root file, on both the base and the head
side of the change.

A file is **test-only** when, on both sides, every route to it passes through
a test target or a `#[cfg(test)]` item. Otherwise it is **shipped**. A file the
planner cannot place is shipped.

Folder names decide nothing. These are in the tree today:

| File | Looks like | Is |
| --- | --- | --- |
| `biscuit-terminal/cli/tests/fixtures/tiny.png` | a test fixture | shipped: `src/commands/image.rs` embeds it |
| `claudine/lib/src/composition/schema/tests.rs` | source | test-only: its `mod tests;` is under `#[cfg(test)]` |
| `biscuit-terminal/lib/tests/l1/parity_helpers.rs` | one package's test | test code of `biscuit-visualized` too, through `#[path]` |

When another package's target contains the file, that package is selected
too, under the same classification.

### R2: Narrow a test-only Rust change

When all of a package's changed Rust files are test-only, a pull request plans:

- **lint**, under [R4](#r4-credit-local-lint);
- **the reached tests**: the changed tests, plus the tests that reach a changed
  helper, on every environment the event schedules;
- **a higher tier** (L2, browser) only when a reached test belongs to it;
- **no dependent compile check.**

Rules:

- The selection comes from Tree Hugger's blast-radius library, not from parsing
  a command's output.
- The planner widens to the **whole test binary** when a change has a search
  limit, a name-only match, a file-level edit, a recovered parse, or no test
  found. It widens to the **whole package** when the binary is not known.
- A change confined to targets no CI configuration builds, such as the
  `prompt-tests` binaries, plans no test cell.
- A filter that selects no test in the build fails the cell, as it does today.
- A push to `main` never narrows. A narrowed pass never satisfies a full cell.
- Under the `notes` authority, a push to `main` omits Linux when its pull
  request's run passed on the identical tree and base. That omission must not
  cover a package the pull request narrowed: its full Linux cells still run on
  the push. Otherwise the full suite would run nowhere.

The existing exception, where a narrowed run on any machine satisfies the Linux
cell, rests on the test code being unchanged. It does **not** apply here. This
evidence counts only for its own environment, exact tree, and exact filter.

### R3: Hash only what a cell reads

Evidence identity changes in two ways.

**Dependencies contribute their shipped files only.** A cell hashes its own
package in full, and leaves out the test-only files of the packages it depends
on. A `darkmatter` test edit then leaves `darkmatter-lsp` evidence reusable. A
dependency's test file that the package does compile (R1, last row) stays in.

The plan names the left-out paths, so every reader hashes the same set. The
rule stays safe across commits because a file can only become shipped through
an edit to a file that is already hashed, such as the one declaring its `mod`.

**Just files contribute what the gate uses.** The identity hashes the recipes
the gate reaches, the variables those recipes use, and every `set` line, after
resolving imports. It ignores:

- comments, `[group]`, `[doc]`, and `[private]`;
- variables, imports, and modules that no reached recipe uses.

An attribute that changes execution, such as `[working-directory]` or
`[positional-arguments]`, still counts. So does any attribute the parser does
not recognize.

Both rules change every identity once, so evidence recorded earlier is lost at
that point. **R3 lands before the evidence authority becomes `r2`**, so that
durable evidence is never recorded under the old identity.

### R4: Credit local lint

Lint is already planned only on `ubuntu-latest`. Today a local pass is never
credited: under `notes` lint stages no evidence, and under `r2` the public inbox
accepts a lint observation only from hosted `ci.yml`.

- The pre-push hook publishes a lint observation, and ingestion admits it with
  the same trust and checks as a local test observation.
- A Linux host's pass satisfies the lint cell.
- A pass from another OS satisfies it only when the package compiles the same
  code on both. The planner evaluates the package's `cfg` conditions,
  target-specific dependencies, and build script for both targets. Any
  difference, or a condition it cannot evaluate, keeps the Linux cell.
- Both runs use the same toolchain, arguments, and `-D warnings`.
- A lint cell that carries other work, such as `test-toolkit`'s archive-path
  guard, is credited only when that work has its own proof.

On 2026-12-25, 143 of 7,231 Rust files mention a condition that can separate
Linux from macOS, so most packages should qualify.

### R5: Select justfile checks by recipe

No recipe runs because a justfile changed. An edit selects the Rust tests that
read the file. One `biscuit-icon-cli` test only looks for the text
`--features image`, and costs a compile of that package's whole test build.

- The planner compares both sides by parsed recipe. This includes the owner
  triggers for `tools/test-audit/justfile` and `just/distribution.just`.
- A test may declare the recipes it checks. It is then selected only when one
  of them changes in something other than comments or descriptive attributes.
- A test that declares nothing is selected by any edit, as today. Some tests
  read comments on purpose: `justfile_carries_no_stale_kache_policy_text` is
  one.
- Tests that only check justfile text move to one small package with few
  dependencies. Tests that execute a recipe stay where they are.
- A recipe that a CI gate runs keeps selecting the gates it selects today.

A script that no test runs or reads gets a syntax check, through the existing
maintenance-script registration, instead of its package's Rust gates.
`scripts/sync-recipe.sh` is the first.

### R6: Observe source changes before relying on them

For a change that includes shipped source, the planner runs today's scope and
records the narrower selection beside it: the tests reached, each limit, and
whether it would have widened. The run report compares that record with the
tests that failed.

A **miss** is a test that failed because of the change and was not in the
selection. Each miss is recorded with its cause.

The record is advisory. It never changes a cell, evidence, or `ci-gate`.

Before source narrowing is proposed to the author, three gaps need an answer:

- **Silent gaps.** In commit `5a62dca7d`, the new function
  `prompt_launch_presence` reached no test and reported no limit.
- **Other packages.** The package search does not follow callers into
  dependents.
- **macOS.** No run after a merge covers macOS, so a test missed there has no
  later full run to catch it.

## Measurements

`hug blast-radius --depth 3`, optimized build, on the author's Mac, 2026-12-25.
"Reached" counts placed tests. Totals count test attributes in the source, so
they approximate what nextest lists.

| Change | Package | Reached | Total |
| --- | --- | --- | --- |
| `fix/schematic-improvements` | `claudine-gen` | 1 | 169 |
| | `darkmatter` | 28 | 6,914 |
| | `claudine` | 204 | 4,996 |
| | `claudine-cli` | 518 L1 binary, 975 unit, 33 L2 | 5,003 |
| `972fecc93` (source) | `claudine-cli` | 8 | 5,003 |
| `9f9c3e5fa` (source) | `biscuit-terminal` | 37 | 1,078 |
| `ae3ddfae8` (source) | `biscuit-file` | 286 | 859 |
| `5a62dca7d` (source) | `simplified-schema` | 6 | 1,026 |

Each package took 1 to 20 seconds. `claudine blast-radius`, which covers the
whole repository, had not finished after 280 seconds in an unoptimized build.
The planner therefore calls the package-level library, and only for packages
whose Rust files changed.

Narrowing shortens test runs, not compilation. Larger savings come from cells
that are no longer planned.

## Constraints

- **Determinism.** The same trees give the same plan on every OS. The analysis
  version is part of the planning context, so a plan made by another version is
  never reused.
- **Planner size and time.** The planner ships as a pinned binary, so it links
  only the Rust grammar. An analysis that fails or exceeds its time limit
  falls back to today's scope, and the plan says so. The fallback must not
  make two hosts share one lookup key for two different plans.
- **Reasons.** Every narrowed, widened, or dropped cell says why in the plan.
- **Versions.** The plan, identity, and observation changes follow
  `docs/cicd/schema-versions.md`, including each listed mirror.
- **Reference corpus.** The frozen cases in `ci-planner/tests/fixtures/reference/`
  prove parity with the retired Python planner. A case this feature changes on
  purpose moves to a Rust-owned expectation. The others stay byte-identical.

## Phases

1. **Evidence identity** (R1's classifier, R3). First, because of the `r2`
   deadline.
2. **Test-only Rust changes** (R2), including the completion check and evidence
   rules for the new filters.
3. **Local lint** (R4).
4. **Justfiles and scripts** (R5).
5. **Source observation** (R6).

Each phase updates `docs/cicd/test-inputs.md`, `docs/cicd/evidence.md`,
`evidence-client/docs/input-identity.md`, `ci-planner/docs/`, the `rust-devops`
skill, and `CLAUDE.md` where they describe the behavior it changes.

## Acceptance

The diff of `fix/schematic-improvements`, applied to a tree with this planner,
is frozen as a fixture. Planned as a pull request with no evidence:

- at most 22 cells execute, down from 29;
- no `check` cell, no `claudine-gen` L2 cell, and no `darkmatter` browser cell
  is planned;
- `claudine-gen` L1 names exactly one test;
- no `schematic` package has a cell, as today;
- `sync-recipe.sh` plans a syntax check and no other `repo-deps` gate.

The 22 is a hand estimate made before implementation. If the planner's figure
differs, the implementation log explains each cell.

Also required:

- The fixture's just edits move no gate-input identity. Changing a line in
  `_test` still moves every test gate.
- A `darkmatter` test edit moves `darkmatter`'s identity and not
  `darkmatter-lsp`'s. Editing `parity_helpers.rs` moves `biscuit-visualized`'s.
- Editing `tiny.png` selects `biscuit-terminal-cli` as shipped source.
- A Mac lint pass satisfies a package with no OS-specific code, and is refused
  with a named reason for one with Linux-only code.
- Every widening condition in R2 has a test showing that it widens.
- A narrowed pass is refused for a full cell and for another environment.
- After a narrowed pull request passes, the push that merges the identical tree
  plans the narrowed packages' full Linux cells.
- A source change plans exactly the cells it plans today, plus the R6 record.

## Out of scope

- Narrowing source changes on a pull request.
- Skipping compilation of a selected package.
- Languages other than Rust.
- Porting that branch's research-workflow exclusion from the retired
  `affected_scope.py`. That belongs to the branch when it is rebased.
