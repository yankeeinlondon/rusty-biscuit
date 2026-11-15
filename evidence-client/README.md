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

The library is being built in stages. Today it fixes the public seams and
the document generations it reads; the operations themselves report
`Unimplemented` until they land. See [the overview](docs/overview.md) for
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
- [Frozen behavior corpora](docs/fixtures.md): the Python parity and
  qualification fixtures the port is checked against
- [Dependencies](docs/dependencies.md)
