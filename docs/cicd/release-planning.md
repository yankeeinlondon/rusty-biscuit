# Planning the evidence a release needs

This page explains how to ask the CI planner which test results a release
must have before it may publish, and how to read its answer. It assumes you
know CI and Rust, not this repository.

## Background: the planner and its plan

CI in this repository does not run every test on every change. A planner
(the Rust `ci-planner`, in [`ci-planner/`](../../ci-planner/README.md)) reads what changed and schedules work per
package, per operating system, per gate. Each unit of work is a **cell**,
identified by `{package, environment, gate}`, for example
`alpha-core / macos-latest / L1`. A **gate** is one kind of work: `lint`,
`check` (compile without testing), or a test tier (`L1`, `L2`, `browser`).
There are four **environments**: `ubuntu-latest`, `macos-latest`,
`windows-latest`, and `wsl2-ubuntu`. The planner writes its decision as one
JSON document, the **resolved plan**. Its field contract is in
[`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#resolved-plan).

For a pull request, the planner selects packages from the diff and plans only
the environments that event runs (Linux and macOS). A release needs more than
that: a package may publish only once **all four** environments prove it. The
release mode answers "which cells must pass before these packages can be
released?" It uses the same selection rules, so it can never ask for less, or
for something different, than ordinary CI would.

## Run it

Write the release candidates to a file, then pass it to the planner. The
release path writes this file for you: `python3 scripts/ci/release_path.py
request --head-sha H --request-out request.json --packages-out packages.json`
lists the untagged release-enabled versions at `H` (see
[Releasing a version](../releases.md#how-publication-is-authorized)). In CI the
one release job, `release-publication.yml`, writes the file itself: for a
draft, `release_path.py draft-calculate` writes it from release-plz's
calculation at `main`'s tip H; for an accepted or resumed release,
`release_path.py admit` writes it from the guard's verdict (planned at H) or
from the stored batch (planned at the batch's authorized head). The plan is
then handed to `release_path.py propose` or `release_path.py publish`
([Evidence ingestion](evidence-ingestion.md#the-one-release-job)). The release
job plans with the planner release `main`'s pin names, never with the candidate being
released, so until the first planner release is pinned it fails at its
planner install step
([Operating the CI planner](../../ci-planner/docs/operations.md#the-pinned-planner)).
By hand:

```sh
cat > /tmp/release-packages.json <<'EOF'
{"kind": "release_packages", "schema_version": 1, "packages": ["git-wt-cli"]}
EOF
bash scripts/ci/ci-planner.sh calc select \
  --release-packages-file /tmp/release-packages.json \
  --head "$(git rev-parse HEAD)" --plan-out /tmp/release-plan.json
```

`scripts/ci/ci-planner.sh calc` builds the planner from this checkout (a
no-op when nothing changed) and runs it. The command prints the resolved
plan, and `--plan-out` also writes it to a file. Release mode always prints
the full resolved plan, never the shorter legacy scope document that
ordinary runs print by default.

Release mode takes no diff and no event, so it can be combined only with
`--base`, `--head`, `--plan-out`, and `--resolved-plan`. A changed-file list,
`--all`, `--event`, `--all-environments`, `--proven-event`, `--environment`, `--anchors`,
`--accepted-cells`, `--accepted-environment`, `--constraints`, `--apply-to`,
`--deleted`, `--renamed-from`, or `--evidence-rejections` is refused. A
release is judged against the stored evidence records, so the planner does
not apply any evidence here.

## The input file

The file is one JSON object with exactly three fields:

| Field | Value |
|---|---|
| `kind` | the string `"release_packages"` |
| `schema_version` | the integer `1` |
| `packages` | the release candidates: distinct, non-empty workspace package names, in any order |

The planner checks the file before it reads the workspace. It refuses any
other shape and names the file and the bad location in the error, for
example `packages[2] repeats 'a'`. That covers a duplicate or empty name, a
name that is not a string, a missing or unknown field, a `null`, a duplicate
JSON key, trailing content, `NaN`, a byte-order mark, and bytes that are not
UTF-8. After loading the workspace it also refuses a name that is not a
workspace member.

An empty `packages` list is valid. The plan then has no packages and no cells:
there is nothing to release.

## How the cells are chosen

```mermaid
flowchart LR
    F[release-packages.json] --> V{valid?}
    V -- no --> E[error, nothing planned]
    V -- yes --> R{enabled in release-plz.toml?}
    R -- no --> I[release_scope.ineligible_packages]
    R -- yes --> S[selected like a source change]
    S --> C[cells on all four environments]
    S --> D[unchanged consumers compiled in the check cell]
```

- **Eligibility comes from `release-plz.toml`.** The planner reads it with
  the same loader that publication uses. A requested package the file does
  not enable (`release = true`) is listed in
  `release_scope.ineligible_packages` and gets no record and no cell.
- **An eligible candidate is selected as if its source had changed.** It gets
  the cells its own `[package.metadata.ci]` policy requires.
- **All four environments are planned, whatever their `events` say.** The
  environment table is used as it is: the planner changes no capability, so a
  test tier an environment cannot host is still a capability gap.
- **Linux, macOS, and Windows each lint and check.** As in every plan, WSL2 has
  no `lint` or `check` cell: Linux's answers for it.
- **Unchanged consumers widen the evidence, not the release.** A package that
  depends directly on a candidate is listed in `reverse_dependencies`, and
  the candidate's check cell on each of those three systems compiles it (that
  cell's `dependents`). The consumer gets no record or cell of its own, and it is not
  added to the packages being released.

## Read the result

Release mode adds one field, `release_scope`, that no other plan carries:

```json
"release_scope": {
  "packages": ["alpha-core"],
  "ineligible_packages": [
    {"package": "delta-tool", "reason": "not enabled for release in release-plz.toml"}
  ],
  "environments_without_cells": []
}
```

A reader deciding whether a release may go ahead looks at these fields:

| Question | Field | When it means "not ready" |
|---|---|---|
| What is being released? | `release_scope.packages` | — (an empty list means nothing to release) |
| Was a requested package refused? | `release_scope.ineligible_packages` | the request is wrong; fix the candidate list |
| Is an environment missing entirely? | `release_scope.environments_without_cells` | any entry: an environment with no cell cannot prove the release on that OS |
| Is a required cell impossible to run? | `policy_gaps` | any entry: a capability gap, governed or not, does not count as a pass for a release |
| Which consumers need compiling? | `reverse_dependencies`, and `dependents` on a `check` cell | they are proven by that check cell's result |
| Which results are needed? | `cells` | each cell needs a qualifying pass |

A capability gap looks like this in `policy_gaps`:

```json
{"package": "alpha-core", "area": "alpha", "environment": "windows-latest",
 "gate": "L2", "capability": "tmux", "governed": true,
 "policy": ".github/ci/environments.json", "owner": "@yankeeinlondon",
 "reason": "no Windows port", "expiry": "2027-01-31"}
```

The plan also differs from an ordinary one in two small ways. Its
`change_inventory` says `diff_available: false` with a reason, because no
diff was read. Its candidates appear in `source_packages`, and their areas'
`selection_reason` reads `release candidate package(s) …`.

`schema.validate_resolved_plan` checks `release_scope` against the rest of the
plan: every candidate has a package record, no ineligible package has one,
and `environments_without_cells` lists exactly the environments that own no
cell.

A complete example, generated from a small made-up workspace, is committed at
[`evidence-client/tests/fixtures/release-plan/`](../../evidence-client/tests/fixtures/release-plan/README.md).

## Reviewed releases: planning from H to A

A Release PR starts at a tested commit **H** and, once merged, lands as
commit **A**. The only difference between them should be the release edit:
versions, changelogs, internal requirements, and `Cargo.lock`. Re-testing
everything that edit touches would throw away the evidence H already has,
so the ordinary planner (not release mode) accepts a release comparison and
trims exactly that work:

```sh
bash scripts/ci/ci-planner.sh calc select --repo CHECKOUT --resolved-plan \
  --event push --base H --head A \
  --release-comparison comparison.json --release-guard "$(command -v release-guard)" \
  --plan-out accepted-plan.json
```

`comparison.json` is the output of `evidence-client release comparison`
([Release comparison](../../evidence-client/docs/release.md#release-comparison)).
When it is `verified`, the planner runs the guard over H and the head and
records the result as the plan's `release_comparison`, whose `outcome` is
`conforming`, `rejected`, or `unavailable`. A changelog that compiled code
embeds, or that a test reads, is `rejected` with reason `changelog-input`
and its `path`, because changing it would change what the evidence at H
proved. CI's **Release guard** check reads this projection
([The Release guard check](../releases.md#the-release-guard-check)), and
publication requires it to be `conforming` at A.

Only a `conforming` comparison trims anything, and it trims only the work the
release edit itself causes, between H and the head:

- **A pull request at exactly H** owes nothing for the edit.
- **A push, or an incremental coverage anchor, that starts at or below H**
  still owes the changes from its start up to H. An older anchor therefore
  keeps the work for every earlier change, even one that touched the same
  manifest or lockfile as the release edit.
- **Everything else keeps its ordinary selection.** A full anchor group, an
  anchor that is not an ancestor of H, and an explicit full run (`--all`)
  are not trimmed at all. Cells reopened by published evidence and cells
  added by a policy correction do not come from the diff, so trimming never
  removes them.

`release_comparison.applied_environments` names the environments whose
selection was trimmed this way, and `change_inventory` still reports the
event's actual diff. Only the trusted planner may produce this field, and a
plan carrying it is never shared: a request with a release comparison (or a
release-packages file) has no shared planning context, and a looked-up
selection that carries `release_scope` or `release_comparison` is refused as
an `invalid` candidate
([Reusing a selection](../../ci-planner/docs/plan-reuse.md#plan-fields-checked-against-the-context)).
The field contract is in [Schema versions](schema-versions.md#resolved-plan).
