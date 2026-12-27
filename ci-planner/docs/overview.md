# How the CI planner works

`ci-planner` answers one question for CI: given a change, which
`{package, environment, gate}` cells must run, which can reuse earlier
passing evidence, and which rows the workflows should dispatch. A *cell* is
one unit of work, for example "run `sniff`'s Level 1 tests on
`ubuntu-latest`". A *resolved plan* (also called a *selection*) is the JSON
document that lists every cell and how it will be satisfied.

## Where the planner runs

Every caller that plans CI scope uses this planner:

| Caller | How it runs the planner |
| --- | --- |
| The pre-push hook (`ci-push`) | links the library and plans each reviewed push in process |
| `just ci-local`, `just ci-seed`, `just cross-check` | run the CLI through `scripts/ci/ci-planner.sh`, which builds it from the checkout first |
| repo-deps' tests that read a real plan (`ci-build`, `ci-rollup`) | run the launcher with `BISCUIT_CI_PLANNER` set by the `build-ci-planner` Nextest setup script, which builds the checkout's planner before any test starts; without it they fail rather than build |
| Hosted CI (`ci.yml` scope, release publication) | installs the pinned release with the `setup-ci-planner` action ([installation](installation.md)) |

`scripts/ci/ci-planner.sh calc ARGS…` runs a fresh calculation and keeps the
binary in step with the checkout (`cargo build --release --locked`, a no-op when
nothing changed). `scripts/ci/ci-planner.sh carried ARGS…` operates on an
already-resolved plan and needs no Cargo: it runs a built binary whose
`compatibility --json` reads the plan's generation. `BISCUIT_CI_PLANNER`
names the binary for both modes; a `ci-planner` on `PATH` is never used.

```sh
bash scripts/ci/ci-planner.sh calc select --resolved-plan -- sniff/lib/src/lib.rs
bash scripts/ci/ci-planner.sh carried project --plan plan.json
```

After a successful review, the hook submits the pristine selection it
calculated as a selection-only inbox submission, which carries no test
outcome, so CI can reuse it ([plan reuse](plan-reuse.md)). It withholds the
submission, printing why, when the planning context is unpublishable, when
the evidence authority is not `r2`, or when the activation does not write.
What every caller looks up and publishes, and how to recover when a lookup
or the pinned planner fails, is in [Operating the CI planner](operations.md).

The hosted path is built but not yet live: no planner release has been
published, so no pin is committed. Until the first release is pinned, the
scope job builds the planner from its own checkout, and the other hosted jobs
that install it fail at the install step
([Pin the first release](operations.md#pin-the-first-release)).

## What you can do with it

| Task | Library call | CLI |
| --- | --- | --- |
| Prepare a planning context and its lookup key | `ci_planner::prepare_context`, `ci_planner::adapter::prepare` | `ci-planner context …` |
| Admit a recorded selection, or calculate one | `ci_planner::admit`, `ci_planner::resolve_selection`, `ci_planner::adapter::resolve` | `ci-planner resolve …` |
| Build the claim a producer publishes | `ci_planner::selection_claim` | `ci-planner resolve --claim-out FILE` |
| Select the cells a change requires | `ci_planner::select` | `ci-planner select …` |
| Search for the tests a shipped change reaches, without changing the plan | `ci_planner::selection::test_code::shipped::candidate_selection` | `ci-planner select --candidate-out FILE …` |
| Check selection bytes before trusting them | `ci_planner::validate_selection` | — |
| Ask the evidence client which cells can reuse evidence | `ci_planner::verify_selection` | — |
| Apply those verified decisions to the selection | `ci_planner::apply_evidence` | — |
| Apply an `evidence-client verify` decision, bound to the selection and context | `ci_planner::adapter::apply_bound` | `ci-planner apply --verification FILE --scope SCOPE …` |
| Re-project an existing plan onto workflow rows | `ci_planner::project_workflow` | `ci-planner project --plan FILE` |
| Replay a reference-compatible `--apply-to` | `ci_planner::apply_carried_evidence` | `ci-planner apply … [--context FILE]` |
| Ask what a cell reads at a commit, one JSON line at a time | `ci_planner::notes::serve` | `ci-planner notes-helper` |
| Ask whether linting a package on macOS or Windows checks what linting it on Linux does | `ci_planner::selection::portability::Portability` | `ci-planner lint-portability` |
| Print what an install check pins (the `ci_planner_compatibility` report) | — | `ci-planner compatibility --json` |

`select` and `apply` take the same flags the retired Python planner
(`affected_scope.py`) took, so its callers moved over without changing
their arguments. `--help` on each lists them.
`apply --context FILE` also reads a `ci_planning_context` document and
refuses a carried selection that contradicts it. Reusing a selection another
planner calculated, and the `context`, `resolve`, and `apply --verification`
commands that do it across separate processes, are described in
[plan-reuse.md](plan-reuse.md).

## The planning flow

```mermaid
flowchart LR
    change["changed paths<br/>+ event"] --> select
    select --> bytes["selection bytes<br/>(canonical JSON)"]
    bytes --> validate[validate_selection]
    validate --> verify[verify_selection]
    ctx["repository, scope,<br/>head, context digest"] --> verify
    verify -->|VerifiedDecisions| apply[apply_evidence]
    ctx --> apply
    validate --> apply
    apply --> plan["applied plan<br/>(rows recomputed)"]
```

1. **Select.** `select` reads the checkout through the `Workspace` trait and
   runs external tools (`cargo metadata`, `git`, the release guard) through
   the `Tools` trait. Production passes `FsWorkspace` and `ProcessTools`;
   tests pass in-memory versions.
2. **Validate.** `validate_selection(bytes, today)` accepts only bytes that
   load strictly, carry a readable `schema_version` (14 or 15, or the
   predecessors 10 to 13), pass the full
   resolved-plan validation as of `today`, and are exactly the plan's
   canonical text. One plan therefore has exactly one byte form, and its
   SHA-256 identifies it.
   The context digest that `verify_selection` and `apply_evidence` bind to
   comes from `PreparedContext::verification_context`, recomputed by the
   receiving command from its own request.
3. **Verify.** `verify_selection` builds the evidence client's
   `VerificationRequest` for every cell of the selection, in plan order, and
   calls the verifier you pass in. It returns `VerifiedDecisions`, which only
   this function can create.
4. **Apply.** `apply_evidence` checks every binding below, then reuses each
   cell whose own decision is `Accepted`, overlays verified known failures and
   blocking dispositions, and recomputes the rows, outcome fields, and owner
   accounting.

```rust
use ci_planner::{VerificationContext, apply_evidence, validate_selection, verify_selection};

let selection = validate_selection(&bytes, today)?;
let context = VerificationContext { repository, scope, head, context_digest };
let decisions = verify_selection(&selection, &context, &|request| decide(request))?;
let applied = apply_evidence(&selection, &context, &decisions, today)?;
```

## Finding the packages that compile a changed file

A changed file selects the package whose directory holds it. It must also
select any other package that compiles it: if `beta`'s library embeds
`docs/guide.md`, an edit of that document changes `beta`. `select` answers
this for every plan that compares two commits, whatever the event.
[A file that a package compiles](docs/cicd/test-inputs.md#a-file-that-a-package-compiles)
shows what a developer sees.

1. **Read both sides.** `Tools::source_tree` gives the files of the base commit
   and of the checkout, with an index of which Cargo targets compile each file.
   When the checkout has uncommitted changes, they are laid over the head
   commit. Each side is read once per plan. Anchored environments each compare
   with their own base.
2. **Classify.** `selection::changes` decides what each changed file is to each
   package that compiles it: shipped, unknown, or test-only. Shipped or unknown
   gives the package ordinary selection. A file that is not Rust and that only
   tests embed becomes a test input.
3. **Keep the owners.** Selection by directory still applies. The step above
   only adds packages, so an unreadable commit loses the added ones and
   nothing else; the plan is then withheld from sharing.

`Tools::source_tree` answers `None` by default. A test or a replay that does
not override it therefore gets selection by directory alone. An implementation
that wraps `ProcessTools`, as the pre-push hook does, must forward `source_tree`
*and* `files`, or it plans less than CI would.

## Narrowing a change to its tests

For a pull request that changes only test code, `select` plans just the tests
that use the change. What that means for a developer, with an example of each
outcome, is in
[When only test code changed](../../docs/cicd/test-inputs.md#when-only-test-code-changed).
It starts from the classification above, before any cell exists:

1. **Check the list.** If a file differs between the two sides and is not in
   the caller's list, or a side cannot be read, nothing is narrowed.
2. **Search.** For each package whose changed Rust files are all test-only,
   `selection::test_code` asks Tree Hugger which tests each edit reaches, and
   turns the answer into selectors for each tier.

### Searching a shipped change

The same search can run for a change to shipped code, but its answer only goes
into a separate document. `select` writes the plan first; then, with
`--candidate-out FILE`, `selection::test_code::shipped` describes the plan it
wrote. It has its own 120-second budget, writes a reason instead of an answer
for a package it cannot search, and cannot change the plan. How to read the
result is in [Candidate selections](operations.md#candidate-selections).

### Restoring what a pull request left out

`context` and `resolve` accept `--reduced-packages-file FILE`, a JSON array of
package names, together with `--proven-event` and `--whole-run-proof`. The
proven event excuses Linux; the listed packages get their full Linux cells back:

```sh
ci-planner resolve … --event push --full-recovery-anchors policy-uncertified \
  --proven-event pull_request --whole-run-proof <sha256> \
  --reduced-packages-file reduced-packages.json   # ["darkmatter"]
```

`--lint-packages-file FILE` is a second list of the same shape, for packages
that need only their Linux lint again because
[no other system's lint can stand for it](#which-packages-lint-the-same-everywhere).
Each gets its ordinary lint cell on Linux, with the cell's other checks, and no
compile check or test there. For `["biscuit-file"]` the plan's only Linux cell
is:

```text
biscuit-file/ubuntu-latest/lint  … restored after the merge: a lint on another system does not check all that Linux lint does
```

Either list alone brings Linux back. The plan then names the packages of both in
`restored`, and Linux is no longer among its `proven_environments`. A list that
is malformed, out of order, or names a package the head does not have is an
error that says which element is wrong, and so is a package in both lists; the
caller plans again without the proof. An empty list restores nothing.

## Which packages lint the same everywhere

Clippy sees only the code that the current system compiles. For a package
with a `#[cfg(target_os = "linux")]` function, a clean lint on a Mac says
nothing about that function. For a package without such conditions, a Mac and
Linux lint the same code. That package is *portable*. To list the portable
packages, and what stops each other one:

```sh
just lint-portability
```

```text
macos-latest: 2 of 4 packages portable
  alpha: eligible
  beta: beta/lib/src/open.rs:12: cfg(target_os = "linux") is true on Linux and false on macOS
  delta: eligible
  gamma: beta (a workspace dependency): beta/lib/src/open.rs:12: cfg(target_os = "linux") is true on Linux and false on macOS
```

The report covers macOS and then Windows, and includes your uncommitted
changes. Each package shows only the first thing found, so fixing it can
reveal another. The planner reads the package's files, tests included, and the
library code of the workspace packages it depends on:

| In the code or manifest | On macOS | On Windows |
| --- | --- | --- |
| `#[cfg(unix)]`, `cfg!(unix)`, `[target.'cfg(unix)'.dependencies]` | portable | refused |
| `#[cfg(target_os = "linux")]` | refused | refused |
| `#[cfg(windows)]` | portable, since neither system compiles it | refused |
| `#[cfg(feature = "x")]`, `#[cfg(test)]` | portable | portable |
| a custom condition, such as `#[cfg(tokio_unstable)]` | refused | refused |
| a build script, a procedural macro, or code the planner cannot follow | refused | refused |

Crates from the registry are not read. Both systems use the version in
`Cargo.lock`, and a manifest that selects one for only one system is refused.

On a pull request, the plan states this answer for each package it lints, in
the Linux lint cell's `native_lint`:

```json
{"package": "alpha", "environment": "ubuntu-latest", "gate": "lint",
 "native_lint": {"macos-latest": {"state": "eligible"},
                 "windows-latest": {"state": "refused", "reason": "alpha/lib/src/lib.rs:5: cfg(windows) is false on Linux and true on Windows"}}}
```

A recorded lint from an `eligible` system then satisfies the Linux lint, so CI
does not run Clippy again. The
[evidence guide](docs/cicd/evidence.md#a-lint-you-already-ran) shows what
you see when that happens. A push, a full run, and a release never state it:
only Linux's own lint counts there.

## Rules for applying evidence

`apply_evidence` refuses a request with an error that starts with
`evidence-binding:`. It refuses before it changes anything, and it never
modifies the selection it is given. It refuses when:

- the decisions were verified against other selection bytes;
- they were verified under another context digest, repository, scope, or
  head;
- they are not one decision per cell in the selection's cell order;
- they carry no gate-input policy digest, or one other than the policy
  compiled into the evidence client;
- an `Accepted` decision has no evidence, or its evidence names another cell;
- the verifier accepted a pending cell that the selection marks not reusable
  (for example, a `check` that compiles unchanged dependents);
- accepted evidence carries a different test filter than its cell.

Some decisions are allowed but have no effect:

- An `Accepted` decision for a cell the selection already settled (a
  governed gap, an omission, or an existing reuse) leaves that cell as it is.
- A `Rejected`, `Missing`, or `Unavailable` decision never reuses a cell,
  even when the verifier's accepted-evidence list still shows an earlier
  pass.
- A companion L1 pass does not reuse a `check` cell on its own. The `check`
  is reused only when its own decision is `Accepted` (with evidence marked
  `covered_by: "L1"`).

`verify_selection` refuses a verifier result that leaves out a cell,
reorders cells, answers for another head or scope, or blocks a cell that was
not requested.

The reference-compatible `apply_carried_evidence` (the CLI's `apply`
without `--verification`) still reads raw `--accepted-cells` files. It is
kept for parity with the retired Python planner's `--apply-to` and for local
tools.
`apply --verification` is the bound path above across a process boundary:
the planner reads the decision document and binds it itself before calling
`verify_selection` and `apply_evidence`.

## Ask for a gate-input identity

A passing test result can be reused on a later commit when the **gate-input
identity** of its cell, a digest of everything the cell reads, is the same on
both ([input identity](../../evidence-client/docs/input-identity.md)). The
Python scripts that keep evidence in Git notes do not compute it themselves.
They start `ci-planner notes-helper` once and ask it.

The command reads one JSON request per line on stdin and writes one JSON
answer per line on stdout, until stdin ends:

```sh
ci-planner notes-helper --repo . <<'EOF'
{"commit":"5033ec8e5…","package":"sniff","gate":"L1","paths":["biscuit-file/lib","sniff/lib"],"additions":[],"exclusions":["biscuit-file/lib/tests/l1/main.rs"],"plan_digest":"9f2c…"}
{"commit":"5033ec8e5…","package":null,"gate":null,"paths":["scripts/sweep.sh"],"additions":null,"exclusions":null,"plan_digest":null}
EOF
{"identity":"c0a1…"}
{"identity":"77de…"}
```

Every member is required in every identity request:

| Member | Meaning |
| --- | --- |
| `commit` | the commit to read, as a full 40-digit ID |
| `package`, `gate` | the cell to answer for; both `null` asks for the identity of exactly `paths`, which is how a maintenance suite's inputs are identified |
| `paths` | the package's `input_paths` from the plan, or the exact paths |
| `additions`, `exclusions` | the plan's `input_additions` and `input_exclusions` when `commit` is the plan's head; `null` for any other commit, or when the plan states none |
| `plan_digest` | the SHA-256 of that plan, repeated in an `unproved` answer; `null` exactly when the two lists are |

| Situation | Answer |
| --- | --- |
| the identity can be computed | `{"identity":"<64 hex>"}` |
| a commit, tree, or file is not in this repository, or the plan's lists are not what its head has | `{"unproved":true,"reason":"…"}`: the older result is not reused |
| a line that is not one valid request (unknown member, wrong type, two values, over 8 MiB) | no answer; the process prints the line number and member on stderr and exits with status 2 |

### Ask whether recorded lints satisfy the plan

A Git note can also hold **command records**: what a developer's machine
recorded when it ran `just _lint`. The same helper decides which lint cells
they satisfy, so no rule about a lint is written in Python. One request covers
every lint cell of a plan:

```json
{"command":"lint","plan":"/tmp/resolved-plan.json","head":"5033ec8e5…","notes":[{"environment":"macos-latest","commit":"5033ec8e5…","blob":"9ab1…"}]}
```

`notes` names each note by the environment it was published for, the commit it
is attached to, and the Git blob that holds it. The answer has one entry per
lint cell the notes say something about:

```json
{"cells":[{"package":"alpha","environment":"ubuntu-latest","gate":"lint","state":"accepted","evidence":{"outcome":"pass","supplied_by":"macos-latest"},"blocking":null,"reasons":[]}],"rejections":[]}
```

| Member | Meaning |
| --- | --- |
| `evidence` | what the planner's `apply --accepted-cells` reads, or `null`. An `outcome` of `command-pass` proves Clippy alone, and `remaining_companions` names the checks the cell still has to run |
| `blocking` | the newest failed lint, or results that disagree and have no order: the cell runs whatever else passed |
| `reasons`, `rejections` | why a record, or a whole note, was not used |

An unreadable plan or note is an answer with a rejection, not an error, and
credits nothing.

A caller must treat a crash, a missing answer, or a nonzero exit like
`unproved`. `scripts/ci/local_evidence.py` does this. It uses the binary
`BISCUIT_CI_PLANNER` names, and otherwise builds the checkout's planner through
`scripts/ci/ci-planner.sh`.

## Byte parity with the Python planner

The planner is a port of the retired Python planner, so its main test is
the frozen corpus in `ci-planner/tests/fixtures/reference/`. Each case
records the argv, every file the Python planner read, every tool it ran, and
the plan and stdout it produced. The replay test answers those reads from
the recording and fails on any read the case did not record.

```sh
just reference-replay   # the Rust planner against every frozen case
```

The corpus can only be recaptured, or replayed through the Python planner,
from a checkout that still has it
([historical tools](../tests/fixtures/reference/README.md#historical-tools-capturepy-and-harnesspy)).

A plan is written as its canonical text: keys sorted by code point, no
whitespace, non-ASCII escaped as `\uXXXX` (astral characters as surrogate
pairs), and no trailing newline. The stdout document keeps member insertion
order instead, as Python's `json.dumps` does without `sort_keys`.

## Replay a real change

`tests/fixtures/example/` holds the changes one real branch made: test code,
Just files, prompts, documents, and a helper script. Run this after changing
what selects a cell, to see the effect on a realistic pull request:

```sh
just example-replay
```

It applies the changes to your working files in a temporary repository, plans a
pull request there, and prints one line for each cell that would run. It never
touches your checkout. It fails when a cell differs from the recorded
`case.json`, or when the plan breaks one of the example's fixed expectations,
such as planning a compile check. If you meant to change the outcome, record it
and review the difference in the commit:

```sh
just example-replay --record
```

A run takes about a minute. CI does not run it, because it needs the whole
source tree; the planner's own tests cover each rule on small fixtures.

If the patch no longer applies because the repository moved on, the recipe names
the files that conflict. Resolve them in `change.patch`, keeping its meaning, or
drop a file that no longer matters.

## Module map

| Module | Owns |
| --- | --- |
| `discovery` | Cargo metadata, workspace members, the member dependency graph |
| `diff` | committed diffs and NUL-separated argument files |
| `inputs` | path ownership, change inventory, test-input scanning, and whether an edited Just file altered the recipes a test or a suite names (`recipes`, [details](../../docs/cicd/test-inputs.md#a-test-of-one-just-recipe-just-recipes)) |
| `maintenance` | maintenance-script registrations: their exact triggers, the paths removed from directory ownership, the checks they attach, and the check that refuses a plan when a bound file is missing ([details](../../docs/cicd/test-inputs.md#registered-maintenance-scripts)) |
| `policy` | the environment table, skip baseline, sidecars, package CI policy, and the suite ownership check that refuses a plan when a companion or maintenance suite is not claimed exactly once, by its owner |
| `selection` | cells, scheduling, post-merge anchors, release readiness, builds; which changed files only tests compile (`changes`) and the tests that use them (`test_code`), or that a shipped change reaches (`test_code::shipped`); whether a lint on another system checks the same code (`portability`) |
| `decisions` | validated selections and decisions bound to them |
| `context` | planning contexts, the implementation and policy digests, approval state, selection claims |
| `admission` | lookup admission, named misses, `resolve_selection` |
| `adapter` | the `context`, `resolve`, and bound `apply` steps: context files, lookup snapshot files, decision documents |
| `notes` | the `notes-helper` conversation: request reading and answers, and which lint cells the command records of a note satisfy |
| `apply` | the evidence overlay shared by both apply paths |
| `projection` | rows, preflight, owner matrix, slices, the legacy scope document |

## Paths on Windows

The planner compares paths the way the Python planner does on the host it
runs on: on Windows, case is folded and both separators are accepted. Paths
inside the checkout are still read with the spelling the workspace stores,
so a case-sensitive source such as a committed Git tree finds `Cargo.toml`
even when the comparison spelling is `cargo.toml`. Error messages quote
paths as Python's `repr` does, so a Windows path shows doubled backslashes.

## Dependencies

| Crate | Why |
| --- | --- |
| `evidence-client` | the JSON model, the shared plan contract, and verification types |
| `biscuit-hash` (`xx_hash`, `sha256`) | planned build keys; the context's policy and approval digests, and (as a build dependency) the embedded implementation digest |
| `sniff` | the package-area name of a manifest directory; uncommitted changes and their line endings |
| `tree-hugger` (`lang-rust` only) | which tests a change to test code reaches |
| `gix` | committed diffs without running `git` |
| `toml` | manifests, Cargo configuration, `release-plz.toml` |
| `regex` | test-input scanning |
| `tempfile` | atomic plan-file writes |
| `thiserror` | `PlanError` |

The CLI adds `clap` and `biscuit-file`.
