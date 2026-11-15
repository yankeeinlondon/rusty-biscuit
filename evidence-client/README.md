# evidence-client

`evidence-client` decides whether CI work can be skipped because qualifying
evidence already exists, and records new evidence after a run. Evidence lives
in one private Cloudflare R2 bucket and is addressed by cell: one
`{package, environment, gate}` unit of planned work.

The area has two packages:

- `evidence-client` — the library. Hosts, rigs, and hosted jobs call it to
  evaluate, record, promote, and certify evidence.
- `evidence-client-cli` — the `evidence-client` binary, for callers that are
  not Rust (Just recipes, workflows, the Python planner).

The library is being built in stages. Evaluation, recording and replay,
the R2 transport, and retention are built; promotion and release
readiness still report `Unimplemented`. See [the overview](docs/overview.md) for
what exists and what is planned.

## Install

```sh
just install          # from this directory
```

## Example

```sh
$ evidence-client compatibility
{"client_version":"0.1.0","existing":{"collection":3,...},"introduced":{"cell_record":1,...},"kind":"compatibility","schema_version":1}
```

## Documentation

- [Overview](docs/overview.md): modules, operations, and their status
- [Qualification](docs/qualification.md): how `evaluate` reads evidence and
  decides each cell
- [Storage](docs/storage.md): the R2 transport and how an append is
  published
- [Recording](docs/recording.md): pending bundles, replay, and the protected
  configuration
- [Retention](docs/retention.md): what is kept, compacted, and deleted
- [Frozen behavior corpora](docs/fixtures.md): the Python parity and
  qualification fixtures the port is checked against
- [Input validation](docs/input-validation.md): how each document format and
  field rejects bad input, and the tests that prove it
- [Dependencies](docs/dependencies.md)
