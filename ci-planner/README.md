# ci-planner

The CI planner decides which `{package, environment, gate}` cells a change
requires and projects them onto the rows the workflows dispatch. It is the
Rust port of `scripts/ci/affected_scope.py`, built to produce the same plan
bytes from the same inputs.

> **Planned.** The library and the `ci-planner` CLI are being built. Until the
> cutover, every workflow, the pre-push hook, and `just ci-local` still run
> `scripts/ci/affected_scope.py`.

- `lib/`: the `ci-planner` library (`ci_planner::select`, `apply_evidence`,
  `project_workflow`)
- `cli/`: the `ci-planner` binary
- `tests/fixtures/reference/`: the frozen reference corpus both planners
  replay ([README](tests/fixtures/reference/README.md))

```sh
just test               # L1 tests for the library and CLI
just reference-replay   # replay the frozen corpus through the Rust planner
just reference-check    # replay it through the Python reference
```

See [docs/overview.md](docs/overview.md) for how the planner is organized.
