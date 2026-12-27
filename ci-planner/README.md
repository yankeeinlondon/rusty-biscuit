# ci-planner

The CI planner decides which `{package, environment, gate}` cells a change
requires and projects them onto the rows the workflows dispatch. It replaced
the retired Python planner and was built to produce the same plan bytes from
the same inputs.

Every caller plans with it: the pre-push hook links the library and plans in
process, `just ci-local` and the other local tools run the CLI through
`scripts/ci/ci-planner.sh`, and hosted CI installs a pinned release
([where it runs](docs/overview.md#where-the-planner-runs)). A selection one
caller calculated can be published and reused by another for exactly the
same planning context, so CI can skip recalculating it; current evidence is
still checked for every cell.

Hosted CI's pinned install is built but not yet live: until the first
`ci-planner-cli` release is published and pinned, hosted jobs that install
the planner fail at that step
([rollout status](docs/operations.md#pin-the-first-release)).

- `lib/`: the `ci-planner` library (`ci_planner::select`,
  `resolve_selection`, `validate_selection`, `verify_selection`,
  `apply_evidence`, `project_workflow`)
- `cli/`: the `ci-planner` binary
- `tests/fixtures/reference/`: the frozen reference corpus the Python
  planner recorded and the Rust planner replays ([README](tests/fixtures/reference/README.md))

## Install

```sh
just install            # from ci-planner/: builds and installs the ci-planner binary
```

Local tools do not need an installed copy: `scripts/ci/ci-planner.sh` builds
the planner from the checkout. CI installs the pinned release asset
([installation](docs/installation.md)).

## Examples

```sh
# Which cells does this change need?
bash scripts/ci/ci-planner.sh calc select --resolved-plan -- sniff/lib/src/lib.rs

# Re-project an already-resolved plan onto workflow rows
bash scripts/ci/ci-planner.sh carried project --plan plan.json

# What a pinned install is checked against
ci-planner compatibility --json
```

```sh
just test               # L1 tests for the library and CLI
just reference-replay   # replay the frozen corpus through the Rust planner
just example-replay     # plan a recorded real change on this checkout
```

## Documentation

- [How the CI planner works](docs/overview.md): callers, the planning flow,
  the rules for applying evidence, and the module map
- [Reusing a selection](docs/plan-reuse.md): planning contexts, lookup
  admission, miss reasons, and the `context`, `resolve`, and
  `apply --verification` commands
- [Operating the CI planner](docs/operations.md): the lookup and publication
  flow, misses, conflicts, sweeping, hook modes, and pinning and recovering
  the hosted planner
- [Installing the planner in CI](docs/installation.md): the setup action and
  how a pin is generated
