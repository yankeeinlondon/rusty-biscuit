# CI contract schemas

Seven documents carry every decision this repository's CI makes. All are
defined once in [`scripts/ci/schema.py`](../../../scripts/ci/schema.py), which
is also their validator.

| Document | Version | Written by | Read by |
|---|---|---|---|
| Resolved plan | 14 | `ci-planner select --resolved-plan` and `ci-planner resolve` (the pinned planner in CI, `scripts/ci/ci-planner.sh` locally) | `ci.yml`, `ci-rollup`, `just ci-local --plan`, the pre-push hook |
| Validation receipt | 2 | the pre-push hook, `scripts/cross-check.sh` | `scripts/ci/local_evidence.py`, the planner, `ci-rollup` |
| Observation collection | 3 | the pre-push hook and `scripts/cross-check.sh`, through `scripts/ci/observation_notes.py` | `scripts/ci/local_evidence.py`, the planner, `ci-rollup` |
| Coverage certification | 2 | protected ingestion: `evidence-ingest.yml`'s `certify` job, through `evidence-client anchors certify` | the anchor store and `evidence-client anchors read`, the planner (`--anchors`) |
| Scope receipt | 1 (retired) | nothing; the pre-push hook once wrote it (`local_evidence.py scope-record`) | nothing live; the readers remain for existing notes |
| Expected manifest | 2 | `just _expected_manifest`, on the execution target | `scripts/ci/completion.py` |
| Completion record | 1 | `scripts/ci/completion.py`, on success only | the area's `ci-rollup verdict` |

The first five describe what CI will do or has certified; the last two are
how a producer job proves it did it. The documents that bind one attempt of a
scoped `main` request to what it tested and observed are defined beside their
writers instead; see [attempt-bound run documents](#attempt-bound-run-documents).
The documents that publish a calculated selection for reuse (the planning
context, the selection claim, the lookup record, the conflict marker, the
lookup snapshot, and the planner's compatibility report, each at version 1)
are Rust-defined by `evidence-client` and not by `schema.py`; see
[plan transport](../../../evidence-client/docs/plan-transport.md) and
[plan reuse](../../../ci-planner/docs/plan-reuse.md).

`contract.json` in this directory is the field contract dumped from that module
so Rust tooling can assert against it without running Python. Regenerate it with
`python3 scripts/ci/schema.py`; `scripts/ci/test_schema.py` fails when it drifts.

For a readable SimplifiedSchema description of validation receipts and
observation collections, see [`schemas/ci-evidence.yaml`](../../../schemas/ci-evidence.yaml)
and its [usage and verification notes](../../../docs/cicd/evidence.md). This
catalog documents the current format; it does not replace the runtime validator.

> **Status.** `ci-planner` emits the resolved plan with `--resolved-plan`, or
> with `--plan-out` alongside the legacy scope document. It replaced the
> Python planner, `affected_scope.py`, which is retired.
> Both receipt producers — the pre-push hook and `scripts/cross-check.sh` —
> write version 2; version 1 is read-only and never upgraded in place.
> `ci-rollup rollup --plan` derives its expected cells from `cells[]`, and
> still reads the legacy *policy* document for the governance of a
> `gates = false` package, which owns no cells at all.
>
> **The `scope.json` projection is still live.** `ci.yml` publishes its
> outputs, and the planner's `legacy_scope_document` (`ci-planner/lib/src/projection.rs`) projects it from the
> same plan — a projection, not a second calculation, so the two documents
> cannot disagree about what CI will run. It carries the area fan-out
> (`scheduled_areas`, `area_slugs`, `area_rows`) and the build owner fan-out
> (`build_owners`): one row per producer that holds a record or runs
> Schematic's fresh-output guard, as `{environment, runner, packages, builds,
> native, fresh_output_guard}`, where a guard-only row has empty `packages` and
> `builds`. `build_slices`, `build_artifacts`, and `build_runners` retain the
> package-keyed artifact inventory for diagnostics; a guard-only row adds
> nothing to them, and they do not determine the job matrix. It carries no per-package environment list: the
> `matrix` and `area_matrix` projections were retired when each executing
> cell became its own dispatch row, and `just/ci-local.just` reads the
> plan's package records and cells instead. The governance metadata of a
> non-gating package has to move into the plan before the policy half can go.
>
> A third document, the rollup's own `ci-results.json`, is **not** defined here:
> it is Rust-owned by `scripts/ci-rollup.rs` and is at `schema_version: 5`,
> versioned independently of the plan's 14, the receipt's 2, and the baseline's
> 3. The plan fields that tool reads are asserted against `contract.json` by
> `plan_fields_match_the_frozen_contract`, so renaming one breaks a test rather
> than silently dropping a field serde never recognized.
>
> Why each document is at its version, and what each generation changed, is
> recorded in one place: [CI schema versions](../../../docs/cicd/schema-versions.md).
> Update it in the same change as any version bump.

## Resolved plan

One document describing everything a run will do, consumed identically by local
validation and hosted CI. It replaces the unversioned scope document, whose
`excluded_environment` field could suppress a *matrix* entry while leaving the
*policy* expecting a CI result for it — the PR #76 seven-cell regression.

Identity and grouping are deliberately separate. **Package is the stored
identity** of every cell, artifact, baseline entry, and receipt. **Area is a
derived grouping field** carried alongside it for presentation and outcome
ownership. A cell whose `area` disagrees with its package record is invalid.

**Every identity appears once.** The validator refuses a plan that lists one
identity twice, before any command writes output from it, because every
reader keys these records and would otherwise drop or double the repeat
without noticing:

| Collection | Identity |
| --- | --- |
| `areas[]` | `area` |
| `packages[]` | `package` |
| `environments[]` | `name` |
| `cells[]` | `{package, environment, gate}` |
| `deferred_environments[]`, `proven_environments[]`, `producing_environments[]` | `name` |
| `source_packages[]`, `reverse_dependencies[]`, an area's `packages[]` | the package name |
| `builds[]` | `key` (a key with two owners) |
| `rows` | `{package, environment, gate}` across every row set |
| `coverage_anchors[]` | `environment` |

For example, a plan whose `cells` carries `darkmatter/ubuntu-latest/lint`
twice is refused with `malformed-receipt: resolved plan cells name cell
darkmatter/ubuntu-latest/lint twice`, and `ci-planner project` and `apply`
exit 1 with nothing on stdout and no plan file. `skip_policy.entries[]` is
not identity-keyed: one cell may carry several approvals, each covering its
own tests or backend.

- `event`, `deferred_environments`, `proven_environments` — optional, absent
  rather than empty, so a plan resolved without an event is byte-identical to
  one from before they existed and the version does not move for them (R9).
  `event` is
  the GitHub event the plan was resolved for; `deferred_environments` lists
  the table's environments that event does not schedule, each with the
  `events` that do; `proven_environments` lists the environments an earlier
  run of another event already validated for this tree (a push to `main`
  after a reused pull request validation plans only the rest). Neither list
  may name an environment the plan also carries in `environments`.
- `change_inventory` — the changed paths, normalized to one repository-relative
  POSIX spelling, de-duplicated, and sorted into exactly one of
  `configuration`, `documentation`, `source`, `other`, with per-bucket and
  total counts. A manual full-scope run consulted no diff and records
  `diff_available: false` with a reason instead of empty buckets, which would
  read as "nothing changed". It is computed from the paths alone and is a
  *sibling* of `change_class`, not a summary of it: `change_class` is derived
  from the gating packages a change selects, so a change to a `gates = false`
  package's Rust source correctly reports `change_class: documentation` beside
  a `source` bucket. `deleted` names the subset the diff reports as removed,
  gated exactly like `paths` and `counts` and declared rather than inferred:
  `git diff --name-only` cannot tell a deletion from a path that is simply
  absent.
- **Every path list in the plan is repository-relative and stays there.**
  One POSIX spelling, no leading `./`, no surrounding whitespace, and — because
  every consumer resolves a listed path against the checkout root — no absolute
  path, no Windows drive prefix, and no `..` component. A path that leaves the
  checkout is rejected by the validator rather than resolved: joining it against
  the root would discard the root, and a *missing* escaping path would otherwise
  be indistinguishable from an ordinary deletion. Applies to
  `change_inventory.paths.*` and `change_inventory.deleted` alike.
- **The archive-path guard has no plan field of its own.** The guard
  (`just archive-path-guard` in `tools/test-toolkit`) checks that tests an
  archive executes do not bake in a path from the machine that built it, and
  it always scans the full eligible tree, so there is no scan scope to plan.
  Whether it runs is the `archive-path-guard` entry in the `companions` of an
  `ubuntu-latest` `lint` cell: `test-toolkit`'s ordinary lint cell always
  carries it, and a change that triggers the guard without selecting
  `test-toolkit` adds a guard-only lint cell marked `companions_only: true`.
  An event that schedules no `ubuntu-latest` gets no guard cell rather than an
  extra runner.
- `areas[]` — one entry per selected area, with the reason it was selected, the
  packages contributing to it, and the `execution_path` that area dispatches
  through — always `rows`, the only form a shipped workflow implements; the
  environment-list form is refused. Nested areas such as `claudine/rendezvous`
  are their own entries, never folded into a parent.
- `packages[]` — the package records: gates, explicit Cargo `targets`, tiers,
  features, backends, native dependencies, and an optional `dependent_seam`
  describing downstream packages compiled inside this package's own check.
  A `gates = false` package holds a record with an empty gate list and no
  cells: a governed absence stays visible without demanding a result.
- `source_packages[]` and `reverse_dependencies[]` — which packages *changed*,
  and which direct reverse dependents were reported but selected nowhere. An
  unchanged dependent receives no area, package record, or cell (AC1); its
  seam is compiled inside the changed package's own `ubuntu-latest` check
  cell, whose `dependents` names it (Open Question 1, Option B).
- `environments[]` — the `.github/ci/environments.json` records the cells were
  resolved against, verbatim: the runner labels, native keys, and capabilities
  that evidence application and the legacy projection read.
- `l1_include_slow` on a package record, and `exclusion` on exactly the
  records whose `gates` list is empty — the policy facts the legacy matrix and
  rollup policy documents are projected from.
- `input_paths[]` on a package record — the manifest directories of its build
  closure, dev-dependencies included. The gate-input identity of a cell is
  computed over these plus that gate's global inputs; a plan that omits them
  makes its cells exact-tree-only for reuse. Optional, because only a verifier
  needs them.
- `input_exclusions[]` and `input_additions[]` on a package record — **versions
  14 and 15 only**: the files that identity leaves out of `input_paths` (another
  package's tests) and adds to them (files compiled from outside every input
  path) at the plan's head. Both sorted lists or neither: absent when the head
  could not be read well enough to say. A verifier recomputes them and refuses
  equivalence when they differ ([input identity](../../../evidence-client/docs/input-identity.md)).
- `reductions[]` and `reduced_packages[]` — **versions 14 and 15 only**, and
  required there: which cells the plan narrowed (`state: "filtered"`) or left
  out (`"omitted"`) because of what changed, each with its `reasons`, and the
  packages among them on `ubuntu-latest`. Both are empty when nothing was.
  The optional `restored[]` names packages whose Linux work a push plans
  again: all of it when their pull request ran only part, and only the lint
  when no other system's lint may stand for Linux's. The package's
  `ubuntu-latest` cells say which.
- `native_lint` on a cell — **versions 14 and 15 only**, optional, and only on
  a pull request's `ubuntu-latest` lint cell: for `macos-latest` and
  `windows-latest`, whether a lint there checks the same code as Linux's
  (`state: "eligible"`, or `"refused"` with a `reason`). An evidence record's
  `supplied_by` names the eligible environment whose lint satisfied the cell;
  it is absent when Linux's own did.
- `clippy_evidence` on a cell — **versions 14 and 15 only**, optional: the
  passing evidence that satisfied Clippy on an
  `ubuntu-latest` lint cell that still executes its companions
  (`companions_only: true`). An object whose `outcome` is `pass` and whose
  `package`, `environment`, and `gate` are the cell's own; `supplied_by`, when
  present, names a native lint the cell's `native_lint` calls eligible.
- `lint_suppliers[]` — **versions 14 and 15 only**, optional, and
  only on a pull request: the environment records of the native lints
  (`macos-latest`, `windows-latest`) the plan schedules nothing for. Never
  empty, sorted by name, and never naming one of the plan's `environments`.
- `evidence_rejections[]` — one coded reason per receipt cell that was refused,
  so a reviewer can tell a missing receipt from a rejected one. Optional.
- `cells[]` — one record per `{package, environment, gate}`, carrying
  `execution` (what will happen), `origin` (where the result comes from),
  `state` (what is true now), `reusable` (whether any local receipt may ever
  satisfy it — false for `check` and for the L1 host an ordinary companion
  suite needs; true for an L1 cell whose only companions are maintenance
  attachments), the target kinds covered, which gate supplied the compile
  coverage, and a selection reason. An optional `companions_only` on a
  `lint` cell says the cell's required work is its companions and not the
  package's own Clippy — the shape a guard-only or script-only selection
  takes, where nothing selected the package's Rust code.
  An executing test cell also carries the `profile` its
  nextest selection runs under — the same answer its expected-test listing and
  its gate command both read — and `requires_node` where that cell provisions
  Node and pnpm. An executing L2 cell also carries `backends`: the
  sorted subset of the package's `l2_backends` its environment can host, which
  is what the producer sets `BISCUIT_TEST_REQUIRED_BACKENDS` to and what
  `completion.py` demands a `backend-proofs.json` entry for. A gap, reused, or
  prohibited cell carries none; the GUI backends stay in the package record
  only. A test cell that runs only some of its tier's tests carries
  `test_filter`: the nextest filterset naming exactly those tests, which the
  producer intersects with the tier expression (`BISCUIT_TEST_NARROW`). In
  versions 14 and 15 the filter is derived text: beside it the cell carries
  `filter_kind` and `selectors`, and a validator rebuilds the filter from them
  ([below](#filter-selectors)). `filter_kind` says why the tests were chosen:
  `test-input` (they read a changed file; L1 on `ubuntu-latest` only) or
  `test-code` (they use changed test code; L1, L2, or browser on any
  environment; only in a pull request's plan). Only an exact-tree receipt cell carrying the same filter for
  the same reason satisfies it, from any host for `test-input` and from the
  cell's own environment for `test-code`
  ([`docs/cicd/test-inputs.md`](../../../docs/cicd/test-inputs.md)). Optional;
  absent means the whole tier.
- **Checks-only L1 cells and maintenance attachments — version 12 and
  later.** A registered maintenance suite (today `sweep`, for
  `scripts/sweep.sh`, and `sync-recipe`, for `scripts/sync-recipe.sh`, both
  owned by `repo-deps`) runs focused Bash checks instead of
  its owner's Rust gates when only its script or fixtures change. Its
  companion record on the owner's cell carries `maintenance`, which has
  exactly two members: `inputs`, the sorted, canonical repository paths its
  result is bound to (at least one), and `cases`, the sorted, unique
  lowercase case IDs an L1 run must report (none on lint, at least one on
  L1). The record also needs a nonblank `recipe`, which runs once per case:

  ```json
  {"name": "sweep", "recipe": "bash scripts/sweep-tests.sh", "environment": "macos-latest",
   "counts": null, "counts_reason": "a maintenance suite reports one result per listed case",
   "maintenance": {"cases": ["configuration_invalid_floor", "…", "space_query_failed"],
                   "inputs": [".github/workflows/_package-ci.yml", "…", "scripts/sweep.sh"]}}
  ```

  An L1 cell with `companions_only: true` is a **checks-only** L1 cell: it
  runs its companions and no Cargo work, so it carries no `profile`,
  `test_filter`, `build`, or `backends`, and its `target_kinds` is empty.
  An L1 cell with attachments and Cargo work is a **mixed** cell; it must
  prove both. A checks-only L1 may also carry `cargo_gap`: a governed,
  unexpired capability gap (`{governed: true, capability, owner, reason,
  policy, expiry}`) for the owner's Cargo half on that environment, such as
  WSL2 on a full run, so the Bash cases still run beside it. `cargo_gap`
  rides only on a checks-only L1 (executing or not), never beside `gap`.
  The results such a cell stages are described in
  [recording](../../../evidence-client/docs/recording.md#checks-only-and-mixed-cells).
- A `known-failure` cell (`execution: omit`, origin `local` or `prior-local`,
  `reusable: true`) is a verified failure observed off this run: it launches
  no producer, keeps its area's audit, and rolls up as `FAIL`. Its
  `failure_reason` comes with exactly one proof: the legacy `evidence`
  locator from `--failure-decision`, or a `blocking_evidence` of kind
  `failure` from `--blocking-evidence`, whose `reason` it equals.
- `blocking_evidence` — **amended into versions 10 and 11, optional**: the
  evidence verifier's typed disposition, `{kind, reason, references}`, where
  `kind` is `failure` or `conflict`, `reason` is nonempty, and `references`
  is a nonempty list of unique `{identifier, source}` objects (an observation
  ID and the locator an accepted entry would cite for it). Kind `failure`
  rides only on a `known-failure` cell. Kind `conflict` rides only on an
  executing cell: passing and failing results nothing orders, shown as
  context while the cell runs again. `ci-planner apply --selection …
  --blocking-evidence FILE` writes it from a sorted, unique array of the same
  objects plus `package`, `environment`, and `gate`. Absent means what every
  cell meant before the amendment; historical 7, 8, and 9 refuse it.
- `skip_policy` — the snapshot of [`ci-baseline.toml`](../ci-baseline.toml)'s
  approved exact-skip budget: `source` and `content_hash` say which file was
  read and what it hashed to, and `entries[]` carries the approvals that apply
  to this plan's cells, each with its owner, reason, source run, optional
  `backend` and `expiry`, and the exact test identities it covers. Producers
  and the area audit read this and never the file, so a run cannot be judged
  against a policy different from the one it was planned with. An expired
  approval, or one naming a cell the plan does not carry, is refused here.
- `rows` — the dispatch rows derived from the executing cells: per area, the
  `test`, `check`, `lint`, and `wsl` sets plus a scalar `has_*_rows` guard for
  each. A row carries dispatch identity alone — `{package, gate, environment,
  runner}` — and the four sets partition that area's executing cells with no
  duplicate key. Optional and derived: the planner's `row_sets` computes it,
  and every consumer re-derives rather than trusting a carried copy.
- `builds[]` — the run-scoped build records the executing test cells consume
  (see below). Empty when nothing executes.
- `accepted_evidence[]`, `policy_gaps[]`, `prohibited_cells[]` — the three
  reasons a cell is not executed, kept as separate lists so none can be
  silently read as another.
- `release_scope` — present exactly on a release-readiness plan
  (`ci-planner select --release-packages-file`) and absent on every other, so
  no other plan changes by a byte and the version does not move for it.
  `packages` are the release candidates the plan selected (sorted; each holds
  a package record), `ineligible_packages` are `{package, reason}` for each
  requested package `release-plz.toml` does not enable (each holds no record),
  and `environments_without_cells` names, in table order, exactly the
  environments of `environments` that own no cell. Such a plan consulted no
  diff, so its `change_inventory` is `diff_available: false` with a reason.
  How to produce and read one:
  [`docs/cicd/release-planning.md`](../../../docs/cicd/release-planning.md).

- `reporting_environments[]`, `reporting_requirements[]`,
  `fresh_output_guards[]` — **versions 11, 13, and 15 only** (and historical 9), and each
  required there even when empty (see [Plan generations](#plan-generations)
  below).
- `reporting_only: true` on a package record — **versions 11, 13, and 15 only** (and
  historical 9): the package has requirement rows in an environment the event
  does not dispatch, and no cell. Its area need not be in `areas`, and the scope projection leaves it out.

### Plan generations

The planner writes version 14 by default. It writes version 15 only when
asked explicitly (`ci-planner select --plan-generation 15`), and every caller asks only when the
evidence activation (`python3 scripts/ci/evidence_client.py activation`) is
`active`. Every current reader reads 10 through 15, so the planner can be
switched without stranding a pinned reader. The version is read before any
other field, and must be the JSON integer itself: `"15"`, `15.0`, and `true`
are refused.

Versions 14 and 15 are versions 12 and 13 plus the change-aware members:
`filter_kind` and `selectors`, `input_exclusions` and `input_additions`,
`reductions`, `reduced_packages`, `restored`, `native_lint`, `supplied_by`,
`clippy_evidence`, and `lint_suppliers`. An earlier generation that carries one is refused:

```text
malformed-receipt: resolved plan version 12: package beta carries input_exclusions, which no version before 14 defines
```

Versions 12 and 13 are versions 10 and 11 plus the maintenance shapes, and
nothing else: a companion-only L1 cell or requirement row
(`companions_only: true` on an L1 gate), a `maintenance` member on a
companion record, a cell's or row's `cargo_gap`, and a coverage anchor's
`component_coverage` and required-cell `components`. The planner still writes
10 through 13 when asked (`--plan-generation 10`), and a plan of any of them is
byte-identical to what that generation always produced. Every generation
before 12, historical ones included, refuses a maintenance shape by
generation, before the field set, at the record that carries it:

```text
malformed-receipt: resolved plan version 10 cell sniff/ubuntu-latest/L1 carries companions_only, which no version before 12 defines
```

A companion-only *lint* cell is as old as version 7 and is not a maintenance
shape. Below, "version 10" covers 10, 12, and 14, and "version 11" covers 11, 13,
and 15, except where a rule names the maintenance shapes.

Versions 7, 8, and 9 are **historical only**. A current reader refuses them by
version, before it checks a single field. Only the readers of stored plans,
`validate_resolved_plan(..., historical=True)` and the evidence client's
historical readers, admit them. Each historical generation must carry the
retired top-level `archive_guard` scan scope, which completes its shape and is
never interpreted. Historical 9 was the reporting generation, and it keeps the
reporting arrays below with the same meaning; 7 and 8 carry none.

Version 11 is version 10 plus three top-level arrays. A version-10 plan, or a
historical 7 or 8, that carries any of them is refused, and so is a version-11
or historical-9 plan missing one. The refusal names the generation's own
reporting partner: 11 for a version-10 plan, 15 for a version-14 one. An empty array states "none". A version-10,
-8, or -7 plan's reporting and fresh-output guard facts are *unknown*, never
empty.

| Array | One entry | Order |
|---|---|---|
| `reporting_environments` | an `environments.json` record. Every `environments` record appears verbatim, and a pull request adds the environments it defers | by `name`, unique |
| `reporting_requirements` | `{package, area, environment, gate, coverage}`: what covering that cell takes, before evidence reuse | by `{package, environment, gate}`, unique |
| `fresh_output_guards` | `{producer, native}`: an archive producer that compiles `schematic-gen`, and that package's native prerequisites there (sorted) | by `producer`, unique |

`coverage` is `{mode, target_kinds, features, invocation: {check_args,
runner_tools}, companions, gap}`, plus `profile` on a test gate (not a companion-only row),
`test_filter` on a narrowed row, `backends` on an L2 row, `dependents` on a
check row, `companions_only: true` on a lint row (or, from version 13, an L1
row) whose work is its companions, and, from version 13, `cargo_gap` beside a
companion-only L1 row. `mode` follows from the gate and the environment's
`archive_only` capability: `native` for a gate that builds no archive or a
companion-only row, otherwise `archive`
where the environment only runs archives and `native-or-archive` elsewhere.
`gap` is null or the cell's governance record; `governed: true` is an accepted
gap, never a pass.

The arrays must agree with the dispatch view. Every row stays inside the
reporting environments and its package's gates. Every cell has a row that
agrees with it on coverage. A dispatch environment's row with no cell is
refused, except on a producing environment or for a reporting-only package.
Each guard names a dispatch environment that builds archives, for a
`schematic-gen` the plan dispatches.

How the planner fills the arrays:

- **Selection comes first.** A version-11 plan selects every cell before it
  looks at evidence or a constraint. That includes a nightly's reopened and
  policy-delta cells. Projection then decides each cell's execution, so
  neither evidence nor a constraint can change which cells are required. For
  the same inputs, planning with evidence and overlaying it later with
  `--apply-to` give the same bytes. The three arrays are the same either way.
- **Requirements** are the cells as selection left them. A reused or
  prohibited cell drops its `profile`, `backends`, and `test_filter`, but its
  row keeps them. On a pull request, the rows for deferred environments come
  from the same comparison selected over every environment. Those rows add no
  cell, build, area, or dispatch row. Other events require exactly the cells
  they dispatch. For example, a docs-only pull request carries all four
  `reporting_environments` and an empty `reporting_requirements`.
- **A reporting-only package** is one whose every requirement is in a
  deferred environment. Its record is marked `reporting_only: true` and keeps
  its closure metadata (`input_paths`, `native`). Its `gates` lists only the
  gates of its rows. `scope.json` leaves it out of `packages`, `policy`, and
  `scheduled_areas`. A package that dispatches cells also lists the gates of
  its deferred rows.
- **Guards** come from the dispatch cells before evidence. There is one row
  per producer that would compile `schematic-gen` for a scheduled
  environment. Reusing every Schematic test therefore keeps the guard. A
  deferred environment selects no guard.
- **Lint and check evidence.** In version 11, lint and check cells take the
  verifier's own per-cell result. The planner does not substitute a passing
  L1 for a check. Lint cells and cells with companions are reusable, except a
  check that compiles dependents and any cell carrying `archive-path-guard`.
  Version 10 keeps the older rules: lint is never reusable, and a check is
  satisfied by its package's L1.
- **Generation mismatch.** `--apply-to … --plan-generation 15` on a
  version-14 plan, or any other pair of different generations, fails with
  `scope-schema:`. The caller then resolves a fresh plan.

A reader that needs the fresh-output guard selection from a version-10 plan,
or a historical 7 or 8, does not treat it as "no guards". The planner's `fresh_output_guard_demand` selects
the producer of every `schematic-gen` test cell instead, whatever its
execution state.

### Filter selectors

A filtered cell runs only some tests of its package's tier. `selectors`
says which, as data, and `test_filter` is the nextest expression built from
them:

```json
{"filter_kind": "test-input",
 "selectors": [{"binary_id": "sniff::l1", "match": "exact", "test": "docs::readme_examples"}],
 "test_filter": "(binary_id(=sniff::l1) & test(=docs::readme_examples))"}
```

| `match` | Runs | Extra member |
| --- | --- | --- |
| `exact` | the one test of that name | `test` |
| `family` | that test and the cases generated under it (`name::case_1`) | `test` |
| `binary` | every test of the binary | none |

The list is not empty, sorted by `binary_id`, `match`, and `test`, and has no
repeats. A name that cannot be quoted safely in a shell (it holds a `'` or a
control character) selects its whole binary instead. A filter may be at most
16,384 bytes, because Windows limits a whole command line; a longer one falls
back to whole binaries, then to the whole tier.

The producer passes the list to the expected-test listing
(`BISCUIT_TEST_SELECTORS`), which records it. `completion.py` then looks up
each selector there and fails the cell when one names no test the cell runs,
so a renamed test cannot leave a filter that passes on its other half.

`execution`, `origin`, and `state` are independent axes. The cross-field rules
that make a combination meaningful — a reused cell must name its evidence, an
accepted gap must name its governing policy entry, a prohibited cell can never
be scheduled — are enforced by `validate_resolved_plan`.

### Build records

A build record is **plumbing, not a result cell**: it describes one immutable
compile configuration, is keyed `{package, producer environment, build}`, and
is never baseline-eligible. Result identity stays `{package, environment,
gate}` and is untouched by any of this.

- `key` — the **planned build key**: sixteen hex digits of xxHash over the
  canonical form of `identity` below. `ci-planner` computes it in-process
  with `biscuit-hash`'s `planned_build_key`, the same function behind
  `ci-build key`, which stays the command-line contract for the key. There
  is deliberately no second implementation.
- `identity` — every plan-known compile-affecting input, stored unhashed so a
  reader can see *why* two cells share or split a key: source commit, lockfile
  digest, pinned Rust and Nextest, compiler host, target triple, Cargo profile,
  encoded flags and config, linker, archive format, package, target kinds,
  isolated feature arguments, native inputs, archive includes, and sidecars.
- `producer` — the one native environment that compiles it. Two owners for one
  key is invalid.
- `artifact` — `build-<package>-<producer>-<key>`. Package-keyed like every
  other store; `build` is an internal artifact tier, never a result gate.
- `compatible_environments` and `compatibility_reason` — where the archive may
  execute, and why. Declared by the producer's contract in
  `environments.json`, never inferred from an OS name.
- `consumers[]` — the sorted `{environment, gate}` cells that execute it.

Derivation happens **after** evidence is applied to the cells, so a cell
satisfied by verified evidence or standing as a governed gap creates no
consumer demand and an all-reused plan derives no build record. (Its owner
projection may still hold a guard-only row; see the `scope.json` note above.) The
`--apply-to` overlay only *removes* demand — it computes no key, which is what
keeps the valid-receipt path free of a Rust toolchain. `lint` and `check` cells
never reference a build: Clippy is another compiler driver and check-only
target kinds may emit no executable (spec section 6).

`validate_resolved_plan` refuses a dangling reference, an unconsumed build,
two owners for one key, an artifact-name collision, a consumer outside its
producer's declared compatibility, unsorted or phantom consumers, a test
execution with no build, and any build attached to lint or check.

A validation receipt's cell may carry an optional
`build = {key, digest}`: the planned key and the producer's realized digest of
the archive whose binaries that cell actually executed, read from the manifest
the consumer verified rather than from any plan's expectation of it. It is
optional because a cell that compiled in place has no archive to name, and
because every receipt written before archives existed must stay readable; both
fields are present or neither is.

### The producer's manifest

`ci-build produce` writes one `<artifact>.manifest.json` per planned key, at
`MANIFEST_SCHEMA_VERSION` 3. It is defined in `scripts/ci-build-archive.rs`
rather than here, because it is Rust-owned on both sides — the producer writes
it and `ci-build verify` reads it — and is versioned independently of the plan.

It carries the plan's `key` and `identity` verbatim, the producer's *discovered*
inputs (rustc, Cargo and Nextest versions, compiler host, target, linker, and
the environment's arch/ABI/libc predicates), the archive's and each sidecar's
size and BLAKE3 digest, the expected test-binary inventory, the runtime assets
the archive carries, optional compiler-work counts, and per-stage timings.

`digest` is the **realized build digest**: xxHash over everything above except
`digest`, `timings`, and `compiler_work`. Those three are excluded because two
runs that produced byte-identical artifacts have to agree on the digest —
which also means that editing any *claim* in the manifest breaks it, so tamper
detection covers the description as well as the bytes.

### The producer's classification

Beside each `<artifact>.status.json`, `ci-build produce` writes
`<artifact>.classification.json` (`ci_build_classification`,
`CLASSIFICATION_SCHEMA_VERSION` 1), and the publisher uploads it as
`build-classification.json` in the same bound `build-status-*` artifact. The
status keeps version 1 and its `stage` vocabulary: `preflight`, `compile` for
a failure in the compile stage, `produce` for any other producer failure, and
`upload` from the workflow. The classification says which stage failed and
which completed:

| Stage | Covers | Failure class without a compiler error |
|---|---|---|
| `preflight` | the toolchain matches the plan | `preflight-refused` |
| `setup` | directories, linker, environment, tool config, sidecar declarations | `setup-failed` |
| `compile` | example builds, `cargo nextest archive`, sidecar builds | `build-interrupted` |
| `archive` | sidecar copies, declared includes, inventory, checksum, source recheck; Nextest's archive-creation exit (103) | `archive-failed` |
| `manifest` | the written manifest | `manifest-failed` |
| `upload` | the workflow's archive upload | `upload-failed` |

The compile commands run with Cargo's plain `json` message format (Nextest's
`--cargo-message-format json`); `json-render-diagnostics` would drop the
`compiler-message` records. The producer relays every rendered diagnostic to
stderr, so the job log reads as an ordinary build. A compile command that
fails **and** carried an `error`-level `compiler-message` is `compile-failed`
(`compiler-error`, or `linker-error` when rustc reports a failed link), with
the first error's code and rendered text; one that fails without it is
`infrastructure` with `build-interrupted`. Diagnostic text is sanitized: no
terminal sequence or control character but newline and tab, at most 20 lines
and 4096 bytes, and a cut excerpt ends with a `[truncated]` line that fits
those bounds. A built record names its archive by the manifest's `digest` and
the archive's BLAKE3.

```json
{"kind":"ci_build_classification","schema_version":1,"package":"alpha","key":"14cb953530ea2927",
 "producer":"ubuntu-latest","artifact":"build-alpha-ubuntu-latest-14cb953530ea2927",
 "outcome":"compile-failed","stage":"compile","completed_stages":["preflight","setup"],"archive":null,
 "diagnostic":{"failure_class":"compiler-error","compiler_code":"E0308","text":"error[E0308]: mismatched types"}}
```

### The consumer's verdict

`ci-build verify --verdict-out <file>` writes the same document it renders, at
`VERDICT_SCHEMA_VERSION`: `accepted`, the environment, the key, digest,
package, and producer it judged, whether the archive's own contents were
listed, every rejection, and `timings`.

`timings` is `{identity_ms, extract_ms, total_ms}` — identity and checksum
checks, then the archive's extraction and listing. It is written for a refusal
too: a cell that never started is exactly the one whose transfer and
verification cost a reader wants. `extract_ms` is how the consumer's extraction
stage is reported apart from its test time, because
`cargo nextest run --archive-file` extracts inside the run. See
[What each stage cost](../README.md#what-each-stage-cost).

## Validation receipt

Version 2 keys evidence per `{package, environment, gate}` instead of per
environment, so results from several hosts combine without overwriting one
another. Each cell carries its outcome, exit code, completion, counts, duration,
bounded failure detail, backend proof, report path, and its **gate-input
identity** — the hash of what its package's build compiles, the global inputs
that gate depends on, and what its Just recipes run
([input identity](../../../evidence-client/docs/input-identity.md)). Two heads with equal gate-input identity for a cell may
share that cell's result; nothing else makes an older result reusable.

Verification *recomputes* that identity over both trees rather than trusting the
one the receipt stored: a stored identity is an unverified claim by the host
that wrote it, and both trees are present locally, so the comparison can be made
instead of believed. The stored value remains as provenance.

A mixed maintenance cell (a nextest selection plus maintenance cases) names
its case results as `report` and its JUnit reports in the optional
`cargo_reports`, a non-empty list of other paths. The field exists only on
the receipt: the observation adapted from it cites every `cargo_reports`
path and then `report`, and its `cell` omits the field.

A gate that produced no report is recorded `partial`. It has an exit code and
nothing to attribute it to, so it is published (the run happened) and refused
for reuse (`incomplete-run`), rather than being made unpublishable or silently
credited as a tested cell.

A `complete` failing run is diagnostic evidence and is rejected for reuse. An
`interrupted` run contributes nothing; an interrupted *cell* inside a complete
run is rejected alone and leaves its completed passing siblings reusable.

### Version-1 receipts

Version 1 has no per-cell outcome: presence in a package list *is* the pass
claim. It is accepted only on exact tree identity, only as pass-only
whole-environment evidence, never through gate-input equivalence, and is never
upgraded in place. Its measurements render as the exact string
`not recorded (v1 receipt)`.

## Observation collection

A note on a commit holds a version-3 collection:
`{schema_version, environment, head, tree, observations[]}`, with the
observations sorted by id. An observation is one run of one cell and is
immutable:

| Field | Meaning |
|---|---|
| `observation_id` | The hex identity of every other field. Republishing the same observation is a no-op; the same id with other content is corruption. |
| `retry_of` | Optional. The id of an observation of the **same cell in the same collection** that this one replaces. Absent declares no retry; `null` is malformed. Time is never used to order runs, nor is the order observations are published: a rig leg names the observation that existed when it started, and a hosted re-run attempt names the earlier attempt of the same run. |
| `producer` | `{kind, host{os, kernel, label?, report_dir?}, workflow?, run_id?, attempt?, seed_id?}`. Kinds: `hook`, `rig`, `hosted`, `seed`. A `hosted` producer names `workflow`, `run_id`, `attempt`; a `seed` producer names `seed_id`. |
| `base`, `scope_identity`, `completion` | As in the version-2 receipt. |
| `cell` | A version-2 receipt cell, unchanged except that `cargo_reports` is left out (its paths are cited in `reports[]`). |
| `proof` | `{nextest_version, target, expected_listing_digest, completion_record_digest}`. Required for `rig`, `hosted`, and `seed`; forbidden for `hook`, which proves through the report counts in its cell. A **failing** observation may omit `proof`, and a failing one that carries it may omit `completion_record_digest`: `completion.py` refuses a run with a failing test, so a completed failure has no record to cite, and it still blocks reuse. A passing observation cites all four. For a `rig` or `seed` observation the two digests name `<package>-<gate>.expected.json` and `<package>-<gate>.completion.json` inside `producer.host.report_dir`, which a reader on that host rechecks byte for byte (another host's directory is accepted with its provenance). |
| `reports[]` | `{path, sha256, bytes, store}` with `store` `host-dir` (under `producer.host.report_dir`) or `artifact`. A complete cell's own `report` must be cited. |
| `features` | Optional. The isolated feature arguments the run used, verbatim; absent means none. The verifier refuses an observation whose `features` differ from the plan build's, so every producer records them: `rig` and `hosted` from the plan's build, `hook` from each package's plan `test_args`, which `just ci-local` passes to `_test` and `_test_l2` verbatim. A `hook` observation published before 2026-10-13 carries none and can satisfy only a cell planned without features. |

**Reading.** The verifier gathers every observation reachable from the head
first, then resolves each `{package, environment, gate}`. A candidate qualifies
on the head's exact tree or on an unchanged gate-input identity; among the
qualifying ones, a retry supersedes the observation it names and a descendant
commit supersedes an ancestor. Unordered results that disagree are
`conflicting-evidence` and the cell executes, so a newer failure is never hidden
by an older pass and a later passing retry restores reuse. A passing
observation also needs its reports: a `host-dir` directory on this host must
hold the exact bytes; one on another host is accepted with its provenance shown;
an `artifact` reference is unavailable unless a probe can retrieve it. A failing
observation blocks whether or not its reports remain.

**Publishing.** `scripts/ci/observation_notes.py` writes the merged collection
to the local notes ref first, then fetches the remote ref into a scratch ref,
unions, re-attaches local notes onto the fetched tip, and pushes without force,
retrying a rejected push up to 5 times. Remote failure leaves the proof local and
the covered cells scheduled for everyone else. A collection over 256 KiB is
refused. Today the hook and `cross-check.sh` publish `hook`-kind observations
built from their version-2 receipts; the `rig`, `hosted`, and `seed` kinds
require proof those producers do not yet write.

### Version 4: command records

A version-4 collection is a version-3 one plus a required `commands` list, for
the lint and check runs recorded at the same commit. It exists only as a Git
note; everywhere else a collection is version 3. The pre-push hook writes one
when it recorded a lint; a note without a command record stays version 3. When
the lints would push a note past its size limit, they are left out and the
test results are still published.

```json
{"schema_version": 4, "environment": "macos-latest", "head": "…", "tree": "…",
 "observations": [],
 "commands": [{"observation": {"observation_id": "…"}, "proof": {}, "members": {"stdout.log": "…"}}]}
```

| Field of a command record | Meaning |
|---|---|
| `observation` | A [command observation](../../../evidence-client/docs/contracts.md): one lint or check run. Its environment, head, and tree are the note's. |
| `proof` | The attempt proof of that same run. |
| `members` | The files those two cite, as name to UTF-8 text. Never empty. |

`commands` may be empty, is sorted by `observation_id`, and never repeats one.
The whole note is at most 1 MiB. `schema.validate_command_collection` judges the
shape; `evidence_client::contracts::parse_note_collection` also reads each
observation and proof and refuses a pair that disagrees. A note with one bad
record is refused whole.

## Scope receipt

> **Retired as a transport.** The pre-push hook no longer publishes a scope
> receipt and no workflow fetches or adopts one: CI's notes fetch excludes
> `refs/notes/ci-local/scope`, and a selection is shared through the evidence
> store's planning-context lookup instead. The format below is kept so an
> existing note can still be read as history.

What the planner selected for one committed `base..head`, published on
`refs/notes/ci-local/scope` — one ref for every host, since scope is
OS-independent — and bound to the exact `{base, head, tree}`. It carries two
documents: `plan`, the canonical resolved plan exactly as `--plan-out` writes
it, and `scope`, the legacy `scope.json` projection `ci.yml` still fans out
from; `plan_schema_version` names the plan's version so a plan migration is
refused as `scope-schema` rather than parsed. A receipt carries a plan of
version 10 through 15, and `plan_schema_version` must equal the carried plan's own
`schema_version`. The version is checked first: a receipt carrying any other
version, including the historical 8 or 9, is a `scope-schema` miss, and CI
resolves one fresh plan rather than upgrading the receipt in place. A reader
that needs reporting facts also treats a version-10, -12, or -14 receipt as a
`scope-schema` miss and plans again, rather than replaying a plan that cannot
answer. `validate_scope_receipt` checks
structure only — that the carried plan validates and names the receipt's base
and head, and that the projection carries every key the workflow reads
(`SCOPE_PROJECTION_FIELDS`) and the plan's packages. The identity comparison
is the verifier's, in R3's order: schema, head, tree, base, then structure.

While the transport was live, CI read it from the event head only and, on a
hit, wrote both documents out in place of running the planner; verified
validation evidence was then applied to the carried plan (the planner's
`--apply-to`) and the projection re-derived from the result, still without
selection. A plan schedules the environments of the event it was planned for
(its optional `event`), so the removed `scope-verify --event` refused a
receipt planned for another event, or for none. Its miss codes are `SCOPE_REJECTIONS`
(`scope-missing`, `scope-schema`, `scope-head-mismatch`, `scope-tree-mismatch`,
`scope-base-mismatch`, `scope-event-mismatch`, `scope-malformed`), kept apart
from the cell rejections below because they refuse a whole document rather
than one outcome.

## Expected manifest and completion record

The two documents a producer job proves itself with, added when each
executing cell became its own dispatch row. They version independently of the
plan and the receipts: how a job proves its cell is not a reason to invalidate
a resolved plan, and the reverse.

**The expected manifest** (version 2) is what `cargo nextest list` found on the
execution target, written by `just _expected_manifest` from the same
`_tier_filter` expression the gate ran with, in the same job, with the same
nextest binary. Per package it carries three disjoint identity sets — `tests`
(must report a result), `ignored` (`#[ignore]` excused it), and `excluded` (the
tier expression did not select it) — plus the provenance without which a
listing proves nothing about a report: `environment`, `tier`, `target`,
`nextest_version`, `from_archive`, and the `selection` (`filter`, `profile`,
`test_args`) it applied. Optional `backends` and `companion_suites` record what
the job was *told* to require; they are cross-checked against the plan rather
than trusted.

A test compiled out by `cfg` on this target appears in none of the three sets:
it does not exist here. That is why a manifest listed on another target is
refused for the comparison outright rather than diffed, and in archive mode the
recorded target is the **producer's** — `cfg` was evaluated when the archive was
built.

Version 1 recorded only the selected identities, so an identity absent from the
report could be a `cfg`-absent test, an ignored one, another tier's, or a lost
one — four verdicts wearing the same silence.

**The completion record** (version 1) is `scripts/ci/completion.py`'s output,
keyed `{package, environment, gate}` like every other stored result. It binds
the tested revision, the run and attempt, the resolved nextest version, the
report inventory the comparison read, and — where the cell has them — the build
key, the gate inputs, the companion suites, and the backends. It is written
**only after validation succeeds** (ruling R10), so `complete: true` cannot
exist without the evidence behind it, and a refusal removes any record an
earlier validation left at the same path. It ships as its own
`completion-<package>-<gate>-<environment>` artifact, separate from the
`always()` status artifact that stays the failure-path diagnostic.

> **The tightened rule.** A missing result is a failure even when its identity
> appears in a skip approval. An *observed* `<skipped/>` may be excused by an
> unexpired entry in the plan's `skip_policy`; silence may not be excused by
> anything. An entry naming no `tests` approves any observed skip in its cell.

**How the audit reads it.** `ci-rollup rollup` attaches a `completion` to every
cell the plan executes — check and lint included — and to no other. It finds
the record by the artifact name `scripts/ci/cell_contract.py` derives, then
requires that the record name that cell, claim `complete`, name the plan's
`head` and the cell's planned `build`, name this run when `--run-id` is given,
and declare exactly the reports uploaded for the cell. It recomputes no expected
identity and no skip: the producer did both before writing the record.
`ci-rollup verdict` blocks an otherwise-green cell whose record fails any of
that (`completion-unproven`), and refuses a record for a cell the plan did not
execute (`completion-unplanned`). Any attempt's record is accepted, so a rerun
of other jobs keeps a passing cell's earlier proof.

A cell with no `completion` — reused, governed, prohibited, or rolled up
without a plan — is the **legacy path**: `--expected-manifest` (version 1 only)
and the exact skip budget apply to it as before, and `skip_evidence_degraded`
is set only there. A version-4 result document carries no `completion` at all,
so it is refused rather than read as a legacy slice.

## Coverage proof

`ci-rollup rollup --out FILE` also writes `coverage-proof.json` in the same
directory, before the area's `verdict` step runs, so a slice whose verdict
fails still records which cells it proved. It judges the slice with the same
rules as `verdict` (completion, governed gaps, exact skips) and the skip
baseline named by `--baseline` (default `.github/ci/ci-baseline.toml`). It
never changes the rollup's exit code, and the result document beside it is
unchanged.

```json
{
  "kind": "ci_slice_proof",
  "schema_version": 1,
  "cells": [
    {"package": "claudine", "environment": "ubuntu-latest", "gate": "L1",
     "disposition": "unproved", "findings": ["completion-unproven"]}
  ],
  "global_findings": []
}
```

- `cells[]` — exactly one row per plan cell of the slice's areas, sorted by
  `(package, environment, gate)`. `findings` are the sorted, unique verdict
  rule codes about that cell, notes included (for example `skip-certified`
  or `policy-gap-accepted`).
- `disposition` — closed; only `proven` claims the whole cell:

  | Disposition | Meaning |
  |---|---|
  | `proven` | `PASS` with no blocking finding |
  | `proven-narrowed` | `PASS` with no blocking finding on a test cell carrying `test_filter`; it proves the narrowed selection, never the whole tier |
  | `failed` | `FAIL`, including an omitted `known-failure` |
  | `missing` | `MISSING`: nothing reported stands for the cell |
  | `accepted-gap` | a governed, unexpired gap the verdict accepted |
  | `skipped-excused` | `SKIP` with every observed skip approved |
  | `nothing-to-run` | `NOTHING TO RUN`: the selection was empty |
  | `unproved` | any other state, or any state with a blocking finding |

- `global_findings[]` — the blocking codes no plan cell owns, sorted and
  unique: `completion-unplanned`, `cell-unscheduled-evidence`,
  `skip-resolved`/`skip-new` for a non-plan cell, `baseline-unreadable` (the
  baseline could not be loaded), and `plan-absent` (the rollup ran without
  `--plan`). Any entry invalidates the whole slice's coverage.
- Not judged here: whether the cell's producer succeeded. A certifier
  reads that from the producer's bound status artifact (`status-*` with its
  `binding.json`), checked against the attempt's job listing.

## Rejection vocabulary

Every refusal to accept evidence names one code from `schema.REJECTIONS`, so the
planner, the verifier, and `just ci-local --plan` describe the same refusal the
same way. Adding a code is a contract change.

### Build rejections

`schema.BUILD_REJECTIONS` is a third, separate vocabulary. `REJECTIONS` refuses
a cell's *outcome* and `SCOPE_REJECTIONS` refuses a whole scope document; these
refuse the **inputs** to a cell that has not run yet, and the three are never
reported in one list.

`ci-build verify` answers them in a versioned verdict document and exits `3` —
distinct from `2`, which still means the tool itself failed. Every one is an
infrastructure verdict a workflow reports, never a test result, and **never
something a consumer may repair by compiling a replacement**. `ci-build`'s own
`REJECTIONS` constant is asserted against `contract.json`'s
`vocabulary.build_rejections`, so a code cannot exist on only one side.

| Code | Refuses |
|---|---|
| `build-manifest-missing` | no manifest where the consumer was told to look |
| `build-manifest-malformed` | not JSON, or missing a required field |
| `build-manifest-schema` | written by another manifest generation |
| `build-digest-mismatch` | the manifest's own fields no longer hash to its `digest` |
| `build-key-mismatch` | the plan names no such key, or a different package/producer/artifact/identity for it |
| `build-source-mismatch` | built at a revision the plan does not resolve |
| `build-environment-incompatible` | this environment is not in `compatible_environments` |
| `build-runtime-incompatible` | the host's or the plan environment's arch/ABI/libc is not the one the archive was built for, or a native library the binaries link does not resolve on the consumer. A library that resolves with different content (a runner image update) is not refused: the consumer prints a `build-runtime-drift` warning annotation and runs the tests, which are the compatibility proof |
| `build-archive-missing` / `build-archive-corrupt` | the archive is absent, or its size or BLAKE3 digest disagrees |
| `build-sidecar-missing` / `build-sidecar-corrupt` | the same, for a declared sidecar |
| `build-asset-missing` | a declared `archive-includes` entry never reached the manifest |
| `build-inventory-incomplete` / `build-inventory-unexpected` | the archive contains fewer, or more, test binaries than the manifest declares |

### Completion rejections

`schema.COMPLETION_REJECTIONS` is a fourth vocabulary, and the only one decided
**on the producer**, before any artifact is published. Each code means "this job
did not prove what it was asked to prove" — never "a test failed" and never "an
input was unreadable by the audit". `scripts/ci/completion.py` exits `1` for a
cell that did not prove itself and `2` when it could not read its own inputs,
so an unreadable input is never reported as an invented test failure.

| Code | Refuses |
|---|---|
| `completion-plan-unreadable` | the plan is absent, malformed, or carries no record for this package |
| `completion-cell-unknown` | the plan carries no such cell, or carries it twice |
| `completion-cell-not-executing` | the cell is reused, governed, or prohibited; nothing ran here |
| `completion-manifest-missing` | a test gate with no expected-test listing to compare against |
| `completion-manifest-schema` | a listing from another manifest generation |
| `completion-manifest-provenance` | the listing cannot say which environment, tier, nextest, or package it describes |
| `completion-manifest-target` | listed on a target other than the one that executed |
| `completion-manifest-selection` | selected with anything but the cell's gate's own tier expression (`schema.CANONICAL_SELECTION`: another tier's marker, an inverted or narrowed expression, a scope naming another package, a predicate no tier uses), another profile, `--run-ignored`, or backends/suites the plan does not declare |
| `completion-report-missing` / `completion-report-malformed` | a staged report was never written, or does not parse |
| `completion-report-duplicate` | one result staged twice, or one identity reported by two selections |
| `completion-test-missing` | an expected identity that no report mentions |
| `completion-test-unexpected` | a reported identity the listing did not expect |
| `completion-test-failed` | the final attempt failed |
| `completion-skip-unapproved` | an observed skip with no unexpired approval |
| `completion-expected-empty` | nothing expected and no plan-recorded reason |
| `completion-companion-incomplete` / `completion-companion-failed` | a declared suite did not complete, or failed |
| `completion-backend-unproven` | a declared L2 backend that nothing proves drove a test |
| `completion-test-stranded` | an L1 listing excluded a test by a tier marker (`level2_`, `level3_`, `browser_`, `real_`, on any path segment) whose area's `test-<tier>` recipe is a stub, so it runs in no tier |

## Coverage certification and anchors

Protected ingestion builds one certification per environment a scoped `main`
request (a push or a main re-check) schedules, named
`ci-coverage-v2-<environment>-<head>-<policy16>`, from what that exact attempt
observed (see
[certify each environment](../../../docs/cicd/evidence-ingestion.md#certify-each-environment)).
`evidence-client anchors certify` writes it under its `--out` directory, and an
environment whose certification is complete stores it in its anchor. The
retired scheduled nightly wrote the first ones, with event `schedule`, and they
stay readable. The document is at version 2; a stored version-1
certification (named `ci-coverage-v1-…`) is still read as history, and only
version 2 admits [coverage components](#coverage-components). `<policy16>` is the leading digits of
`schema.policy_digest`, the identity of the environment's name and scheduling
events, so a run certified under a different schedule policy is a different
name and is simply absent. The document (`certification.json`) is
`{schema_version, run_id, attempt, workflow_path, event, head, tree,
environment, coverage_policy_version, environments_digest, plan_identity,
anchors_used[], certified, cells{executing, reused, accepted_gap, inherited},
covered_cells[], audits{required, passed}}`. `certified` means every
requirement of the environment was met in the attempt, and `audits` counts the
area slices it needed and those that were valid; `covered_cells` is what the environment is
proven for after the run (executed and reused cells plus the cells its anchor
covered that the plan did not reselect), and accepted gaps cover nothing. Each
covered cell is `{package, gate, contract}`, plus `components` for a
maintenance-bearing cell, distinct by `{package, gate}`; `contract` is the
64-hex coverage contract the plan recorded for that cell. A
cell the plan records no contract for, or one narrowed by a `test_filter`, is
never certified: the writer refuses to build the document, as it does for an
anchor that both inherits and reopens one cell. A reopened cell is covered only
as this run executed it. `anchors_used[]` entries are the plan's anchors
without `required_cells`, `inherited_probe`, `component_coverage`, and the
source's `certification_sha256` and `plan_sha256`
(`schema.certification_anchor`), so they keep the shape version 1 gave them.

The coverage contract (the planner's `coverage_contract`) is the identity of
what one cell must prove beyond its name: target kinds, test filter, companion
suites, compiled dependents, and, by gate, the test feature arguments, slow-test
inclusion (`L1`), the declared and hosted backends (`L2`), and the check
arguments (`check`). Two cells with the same name but a different contract prove
different things. For example, adding `wezterm` beside `tmux` to a package's
Level-2 backends changes its `L2` contract on every environment, so a request
whose anchor certified the `tmux`-only cell selects it again.

The resolved plan's optional `coverage_anchors[]` (present on a plan that
anchors environments, such as a scoped push or re-check; the plan version does
not move) holds, per environment, `{environment, mode, anchor, reason,
source{kind, run_id, head, certification_sha256, plan_sha256}, policy_delta[],
inherited_cells[], reopened_cells[], required_cells[], inherited_probe,
component_coverage?}`. `mode` is `incremental` (an `anchor` commit) or `full`
(`anchor` null); `reason` is one of the coded values in `schema.ANCHOR_REASONS`
and must agree with `mode` and `source.kind`. `required_cells` is
`{package, gate, contract, components?}` for every pending cell current
policy requires of the environment; every `policy_delta`, `inherited_cells`, and `reopened_cells`
entry names one of them. A cell is inherited only when the anchor's
certification covered it with the same contract and published evidence does
not contradict it; a cell it did not cover, or covered under another contract,
is in `policy_delta`. A covered cell whose qualifying evidence
(`local_evidence.blocking_evidence`: an unsuperseded failure, or a pass and a
failure nothing orders) requires execution is in `reopened_cells`: it is a plan
cell on that environment, never also inherited, and a full-scope fallback
reopens nothing. A legacy anchor (`covered_cells` null) records no
contract, so it inherits nothing and every required cell the diff does not
reselect is in `policy_delta`. The planner reads the anchors from the document
`evidence-client anchors read` prints (`schema.ANCHOR_INPUT_*`); a
malformed anchor document stops planning with a nonzero exit instead of
producing a reduced plan. A failed read becomes a full-recovery row for every
environment the push event schedules (`mode: full`, `source.kind: none`, null
anchor, `api-failure`), so `required_cells` is recorded even then.

Two optional row members let certification verify what a row inherits; both
were amended into versions 10 and 11 without a bump:

- `source.certification_sha256` and `source.plan_sha256` — both or neither:
  the exact certification and stored plan of the anchor the row was planned
  from, copied from the anchor input. `null` when `source.kind` is `none` or
  `nightly-legacy`, otherwise 64 lowercase hex. Certification refuses to lend
  an inherited cell when the environment's current anchor no longer matches
  them.
- `inherited_probe` — `{packages, cells, builds}`, the would-be inherited
  candidates filtered to the row's final `inherited_cells` and minimal: only
  the packages and builds those cells reference, each kept build's
  `consumers` trimmed to them. Its cell keys must equal `inherited_cells`
  exactly, and certification re-evaluates it against durable evidence to
  rule out a newer failure or conflict. A full row carries an empty probe.

A row without them still loads, but its inherited cells cannot be verified,
so its environment does not advance until a newer plan supplies them.

### Coverage components

A cell that carries a maintenance attachment proves two things that can
change independently: its owner's ordinary work and the attached script
checks. Its coverage entry (in `required_cells`, an anchor input's
`covered_cells`, or a certification's `covered_cells`) therefore carries
`components`, a map from `ordinary` and `maintenance` to a 64-hex digest,
and its `contract` is the SHA-256 of that map's canonical JSON. Every other
cell keeps the single whole-cell digest.

- `ordinary` is the legacy coverage contract of the cell with its
  maintenance companions removed, so it equals the whole-cell digest a
  certification recorded before the attachment existed, and that older
  digest proves this component alone.
- `maintenance` hashes the attachment records (name, recipe, cases, the
  environments the registration names, and input paths) together with the
  LF-normalized content of every input file, so editing the script, its
  fixtures, or any bound input reopens it. No older entry can prove it: an
  anchor certified before the checks existed does not cover them.
- A checks-only cell (including one beside a `cargo_gap`) carries only
  `maintenance`.

Version 12 and later add `component_coverage` to a coverage-anchor row that
has a component-bearing required cell: one `{package, gate, selected,
inherited}` entry per such cell, where `selected` holds the component
digests this plan's own cell runs and `inherited` those the anchor lends.
No component is in both, every named component belongs to the required
cell, and an inherited digest must equal the required one. Certification
covers the cell only when each required component is inherited or selected
by a cell that does that work, so a checks-only or narrowed run never
proves `ordinary`. How the planner and the certifier use the split:
[coverage anchors](../../../evidence-client/docs/anchors.md#coverage-components).

## Attempt-bound run documents

These documents bind one attempt of a scoped `main` request to what it tested
and observed. They are defined beside their writers, not in `schema.py`, and
each has a Python and a Rust reader (except the outcome, whose only reader is
its writer's own, and the run-record set and receipts, which only the client
writes and reads). Every reader checks `kind` and
`schema_version` before any other field, refuses unknown fields, duplicate
keys, and trailing content, and treats `null` as distinct from absent. A
physical artifact name carries the attempt that uploaded it; its member files
keep their logical names. Version history:
[CI schema versions](../../../docs/cicd/schema-versions.md#attempt-bound-run-documents).

| Document | Version | Written by | Read by |
|---|---|---|---|
| `ci_admission` (`admission.json` in `ci-admission-<attempt>`) | 1 | `ci.yml`'s `validation` job (**Admit CI request**), through `scripts/ci/post_merge_report.py admission write`, before any evidence is read | `post_merge_report.py` (`admission head`, `admission recheck`, `record write`), `scripts/ci/runner_loss.py` (the infrastructure retry), `evidence_client::run_records::read_admission` (certification) |
| `ci_artifact_binding` (`binding.json` beside the members) | 1 | `scripts/ci/artifact_binding.py write`, in `_package-ci.yml` and `_wsl-ci.yml` (producer statuses on every event, so a pull request's rerun is attributable too; build statuses) and `_area-ci.yml` (area slices) | `artifact_binding.py verify` (the area audit's retained results, and `post_merge_report.py`), `evidence_client::run_records::ArtifactBinding` (certification, and hosted ingestion's choice among repeated statuses) |
| `ci_slice_proof` (`coverage-proof.json`) | 1 | `ci-rollup rollup` (see [coverage proof](#coverage-proof)) | `post_merge_report.py`, `evidence_client::anchors::SliceProof` (certification) |
| `ci_post_merge_record` (`post-merge-record.json` in `ci-post-merge-record-<attempt>`) | 2 (reads 1) | `ci.yml`'s advisory `post-merge-record` job, through `post_merge_report.py record write` | `post_merge_report.py record read`, `evidence_client::run_records::contracts::PostMergeRecord` (protected ingestion) |
| `ci_build_classification` (`build-classification.json` beside `build-status.json`) | 1 | `scripts/ci-build-archive.rs produce`; `scripts/ci/artifacts/publish.cjs` adds the `upload` stage, and writes the classification of a record its owner never reached (`cancelled` or `build-interrupted`) or whose archive it could not upload (`upload-failed`) | `post_merge_report.py` (the record's version-2 build rows), `evidence_client::run_records::contracts::BuildClassification` |
| `ci_run_record_manifest`, `ci_run_record_start`, `ci_run_record_ref` (under `rb/runs/`) | 1 | protected ingestion (`evidence-client hosted ingest --source-receipt-out`) | the failure reporter, through `evidence_client` |
| `ci_run_record_receipt`, `ci_ingestion_source` (`source.json`) | 1 | `hosted ingest --source-receipt-out`; the ingestion workflow's receipt job | the failure reporter |
| `anchor_certification_outcome` (`outcome.json`) | 1 | `evidence-client anchors certify --run-id … --attempt …`, kept as `coverage-audit-<attempt>` of the ingestion run | people and step summaries |

`evidence-client compatibility` lists every row.

```json
{"kind":"ci_admission","schema_version":1,"repository":"yankeeinlondon/rusty-biscuit","repository_id":1131837348,
 "workflow_path":".github/workflows/ci.yml","run_id":900,"attempt":1,"event":"push","mode":"push",
 "triggering_head":"1111…","admitted_head":"2222…","admitted_at":"2026-11-22T12:09:41Z"}
```

- **Admission.** Every field is required. `event` and `mode` pair as `push`
  with `push` and `workflow_dispatch` with `recheck`. `triggering_head` is
  GitHub's commit for the run and may be older than `admitted_head`, `main`'s
  tip when the run started, which is what the attempt tests. A reader binds
  the document to GitHub's facts of the exact attempt and requires the
  triggering head, then the admitted head, then verified `main` in order on
  `main`'s history. A retry keeps attempt 1's admission.
- **Binding.** `{run_id, source_attempt, admitted_head, plan_sha256, artifact,
  area, producer_job_id, members}`: `artifact` is the logical name, `area` is
  `null` for a status artifact, and `members` maps each member file to its
  SHA-256. An earlier attempt's artifact is accepted only when the attempt's
  job listing shows `producer_job_id` last ran in `source_attempt`; a binding
  naming no producer job is accepted only for the attempt being read. Example:
  `evidence-client/tests/fixtures/run-records/binding-v1.json`.
- **Run record.** `admission`, `github` (the attempt's facts), `plan_sha256`
  and `scope_attempt` or a `plan_unavailable_reason`, `environments[]` (anchor,
  reason, worst observed `coverage`, and counts), `cells[]` (disposition
  `proven`, `failed`, `conflict`, `unproved`, `unavailable`, or
  `accepted-gap`; provenance `executed`, `reused`, `inherited`, or `null`;
  failure class `test-failure`, `build-failure`, `shared-producer-failure`,
  `not-executed`, `incomplete-publication`, or `null`), `builds[]`, and
  `latency`. Unknown measurements are `null`. How to read one:
  [read the run record](../../../docs/cicd/evidence-ingestion.md#read-the-run-record).
  Examples: `scripts/ci/fixtures/run-records/replay/post-merge-record-*.json`.
- **Outcome.** `{run_id, attempt, admitted_head, scoped_request, reasons,
  environments[]}`, each environment `{environment, outcome, reasons,
  covered_cells, blocked_cells, certification}`, where `outcome` is `created`,
  `advanced`, `unchanged`, `refused`, `blocked`, or `error` and
  `certification` names the built certification artifact or is `null`. A
  refused attempt has `scoped_request: false`, its `reasons`, and no
  environments.
