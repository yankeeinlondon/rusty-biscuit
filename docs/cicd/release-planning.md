# Planning the evidence a release needs

This page explains how to ask the CI planner which test results a release
must have before it may publish, and how to read its answer. It assumes you
know CI and Rust, not this repository.

## Background: the planner and its plan

CI in this repository does not run every test on every change. A planner
(`scripts/ci/affected_scope.py`) reads what changed and schedules work per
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
one release job, `release-publication.yml`, runs both commands at `main`'s
tip and hands the plan to `release_path.py publish`
([Evidence ingestion](evidence-ingestion.md#the-one-release-job)). By hand:

```sh
cat > /tmp/release-packages.json <<'EOF'
{"kind": "release_packages", "schema_version": 1, "packages": ["git-wt-cli"]}
EOF
python3 scripts/ci/affected_scope.py \
  --release-packages-file /tmp/release-packages.json \
  --head "$(git rev-parse HEAD)" --plan-out /tmp/release-plan.json
```

The command prints the resolved plan, and `--plan-out` also writes it to a
file. Release mode always prints the full resolved plan, never the shorter
legacy scope document that ordinary runs print by default.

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
- **Lint and check stay on Linux.** As in every plan, `lint` and `check` cells
  exist only on `ubuntu-latest`.
- **Unchanged consumers widen the evidence, not the release.** A package that
  depends directly on a candidate is listed in `reverse_dependencies`, and
  the candidate's `ubuntu-latest` check cell compiles it (that cell's
  `dependents`). The consumer gets no record or cell of its own, and it is not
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
