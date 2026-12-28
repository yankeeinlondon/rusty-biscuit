# evidence-client

`evidence-client` decides whether CI work can be skipped because qualifying
evidence already exists, and records new evidence after a run. Evidence lives
in one private Cloudflare R2 bucket and is addressed by cell: one
`{package, environment, gate}` unit of planned work.

The area has two packages:

- `evidence-client` — the library. Hosts, rigs, and hosted jobs call it to
  evaluate, record, promote, and certify evidence.
- `evidence-client-cli` — the `evidence-client` binary, for callers that are
  not Rust (Just recipes, workflows, Python helpers).

A passing run can stand in for a cell wherever it ran: on a developer
host, a test rig, or a hosted runner. What counts is an **attempt proof**
captured with the run, which the client checks against the plan: clean
committed inputs, the environment's OS and architecture, a native run or a
verified archive as the environment requires (native Windows qualifies;
WSL2 takes only an archive), and the planned coverage. Whether callers
write these proofs is decided by canonical main's evidence authority and
its committed client pin (`evidence-client activation`).

The library is being built in stages. Evaluation, recording and replay,
the R2 transport, promotion, coverage anchors, retention, release
readiness and authorization, hosted ingestion, local inspection, the evidence authority, attempt-proof capture and
qualification, the activation decision, plan transport (publishing and
looking up the CI planner's shared selections), and the Windows and WSL2
failure reports are implemented. Read the
current authority before planning or publishing. The protected cutover
guide covers the transition from Git notes to R2.

## Install

```sh
just install          # from this directory
```

## Examples

```sh
$ evidence-client compatibility
{"client_version":"0.1.0","existing":{"collection":3,...},"introduced":{"cell_record":2,...},"kind":"compatibility","schema_version":1}
$ evidence-client operator cutover --output json
{"authority":"notes","commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","kind":"cutover_reading","reason":"Bootstrap and migration staging","repository_id":1131837348,"schema_version":1,"source":"canonical_main"}
$ evidence-client activation --authority notes
{"authority":"notes","credit":true,"detail":"the evidence authority is notes, so the previous generations stay in use","envelope_version":1,"plan_generation":12,"proof_writes":"legacy","reason":"authority-notes","state":"legacy","writes":true}
```

On GitHub Actions, a push to `main` or a main re-check recovers hosted
results and drains the public inbox before it plans. Protected ingestion
records what it verified and can acknowledge the exact inbox ref. It then
certifies each environment from what that exact attempt observed, never
from the run's gate, so one environment's coverage anchor can advance
while another's stays. See the
[CI recovery guide](../docs/cicd/evidence-ingestion.md).

After each ingestion, the OS failure reporter evaluates `main`'s Windows
and WSL2 evidence and keeps one draft fix pull request per environment.
Preview a report without writing anything:

```sh
evidence-client failure-report preview --out target/failure-report
```

See the [failure reports runbook](../docs/cicd/os-failure-reports.md).

## Documentation

- [Overview](docs/overview.md): modules, operations, and their status
- [Command line](docs/cli.md): every command, its flags, output, and exit
  codes
- [The evidence authority and protected cutover](docs/cutover.md): how callers choose between Git
  notes and R2
- [Public Git inbox](docs/inbox.md), [Hosted evidence](docs/hosted.md), and
  [Local inspection](docs/inspection.md)
- [Input routes and recipes](docs/input-routes.md): which targets compile a
  file at a commit, and what a Just recipe runs
- [Qualification](docs/qualification.md): how `evaluate` reads evidence and
  decides each cell
- [Open work](docs/open-work.md): what `main` still owes after a merge, and
  what to do when a list of tests is missing
- [Storage](docs/storage.md): the R2 transport and how an append is
  published
- [Recording](docs/recording.md): pending bundles, replay, and the protected
  configuration
- [Promotion](docs/promotion.md): carrying merged pull-request evidence
  onto `main`
- [Coverage anchors and whole-run reuse](docs/anchors.md): each
  environment's certified coverage boundary, how one CI attempt certifies
  it, and the whole-run reuse no workflow calls any more
- [Plan transport](docs/plan-transport.md): the planning context, lookup
  records, and conflict markers that let CI reuse a selection the CI
  planner already calculated (operator view:
  [Operating the CI planner](../ci-planner/docs/operations.md))
- [Retention](docs/retention.md): what is kept, compacted, and deleted
- [Failure reports](docs/failure-reports.md): Windows and WSL2 findings,
  verdicts, render safety, and delivery to a draft pull request and comment
- [Release readiness and authorization](docs/release.md): clearing a
  reviewed release, pinning its proven base and accepted revision, recovery, and the `release` and `plan put`
  commands
- [Frozen behavior corpora](docs/fixtures.md): the Python parity and
  qualification fixtures the port is checked against
- [Comparing verifier decisions](docs/differential.md): the Rust and Python
  verifiers on this repository's real Git-note evidence
- [Input validation](docs/input-validation.md): how each document format and
  field rejects bad input, and the tests that prove it
- [Installing the client in CI](docs/installation.md): the setup action, its pin, and
  how the pin is generated
- [Operations](docs/operations.md): provisioning the bucket, its lifecycle rule and
  tokens, usage monitoring, and the capacity inventory
- [Dependencies](docs/dependencies.md)

- [Retirement](docs/retirement.md) explains how to inventory and retire the legacy Worker.
