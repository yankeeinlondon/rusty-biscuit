# Frozen plans

Planner output the Python CI suites read instead of running a planner. Each
file was generated once and is committed as data; a suite that needs live
planner behavior runs the real `ci-planner` binary through
`scripts/ci/real_planner.py` instead.

A file here does not follow the live workspace. Regenerate it with its
command below only when the test that reads it is meant to see the change.

| File | Read by | Generated with |
| ---- | ------- | -------------- |
| `completion/biscuit-terminal-cli-l2.json` | `test_completion.py` (`WorkflowBoundaryTests`) | `ci-planner select --resolved-plan --plan-out FILE -- biscuit-terminal/cli/src/main.rs`, from the repository root |
| `completion/audit-rows.json` | `test_completion.py` (`AuditEndToEndTests`) | the row sets of the suite's five hand-built cell shapes (`reused`, `gap`, `mixed`, `executing-and-reused`, `executing-check-and-reused`), from the Python planner's row adapter: `ci-planner project` refuses these partial fixture plans |
