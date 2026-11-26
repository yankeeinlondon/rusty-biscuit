# ci-planner

The CI planner decides which `{package, environment, gate}` cells a change
requires and projects them onto the rows the workflows dispatch. It is the
Rust port of `scripts/ci/affected_scope.py`, built to produce the same plan
bytes from the same inputs.

Every caller plans with it: the pre-push hook links the library and plans in
process, `just ci-local` and the other local tools run the CLI through
`scripts/ci/ci-planner.sh`, and hosted CI installs a pinned release
([where it runs](docs/overview.md#where-the-planner-runs)).

- `lib/`: the `ci-planner` library (`ci_planner::select`,
  `validate_selection`, `verify_selection`, `apply_evidence`,
  `project_workflow`)
- `cli/`: the `ci-planner` binary
- `tests/fixtures/reference/`: the frozen reference corpus both planners
  replay ([README](tests/fixtures/reference/README.md))
- [docs/installation.md](docs/installation.md): installing the pinned release
  assets in CI (the pin itself is planned)

```sh
just test               # L1 tests for the library and CLI
just reference-replay   # replay the frozen corpus through the Rust planner
just reference-check    # replay it through the Python reference
```

See [docs/overview.md](docs/overview.md) for how the planner is organized, and
[docs/plan-reuse.md](docs/plan-reuse.md) for reusing a selection another planner calculated.
`ci-planner context`, `resolve`, and `apply --verification` run that reuse as
separate workflow steps ([commands](docs/plan-reuse.md#running-reuse-across-separate-commands)).
