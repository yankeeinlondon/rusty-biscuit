# Frozen behavior corpora

The library replaces Python code in `scripts/ci/` and a TypeScript contract
port. Before any of that code changes, its current answers are frozen as
fixtures under `evidence-client/tests/fixtures/`. The Rust port is correct
when it gives the same answers for the same inputs.

There are three corpora:

| Corpus | Freezes | Regenerate / check |
| --- | --- | --- |
| `parity/` | canonical JSON bytes, SHA-256 identities, the v2 receipt adapter, strict-loader refusals, and every validator problem string from `schema.py`, `observation_notes.py`, and `hosted_observations.py` (268 cases) | `python3 -I evidence-client/tests/fixtures/capture_parity.py [--check]` |
| `qualification/` | real calls the Python qualification code made while its test suites ran: arguments, answers, the Git objects read, the files visible, and callback answers (1365 cases) | `python3 -I evidence-client/tests/fixtures/qualification/capture.py [--check \| --replay]` |
| `differential/` | the Python verifier's decisions on this repository's real Git-note evidence: a window of `main`, its note refs, real plans, and the Rust comparison's `report.json` with its expected changes ([differential.md](differential.md)) | `just differential` / `just differential-check` (from `evidence-client/`) |

`robustness/` holds the R2 control documents the input-robustness tests edit
one field at a time: a cell record, a command-observation record with its
`status.json` and completion record, and the cell index, main pointer, and
attachment manifest that name that record. This client wrote them from the
parity collections, and each document's test first checks that it reloads to
the same canonical bytes, so a change to an R2 format fails there and the
fixtures are rewritten in the same change.
[input-validation.md](input-validation.md) maps them to fields.

`hosted-cell/` is a single hosted cell's observation, completion record,
expected listing, and JUnit report, kept as an input fixture.

`macos-push/` is the staging manifest of one real macOS push, reduced to a
few packages. It includes the `archive-portability` results the hook's
archive-path guard stages for a package no plan holds
([recording.md](recording.md#results-outside-the-plan)).

`hosted/emit/` holds two hosted cells (a pass with its completion record, a
failure without one) and the envelope `hosted_observations.py emit` wrote for
each; the `hosted` tests require `hosted emit` to write the same bytes.
Regenerate them with
`python3 -I evidence-client/tests/fixtures/hosted/capture_emit.py`.

`just/` holds Just files and what `just --dump` reported for each: a copy of
this repository's `justfile` and `just/*.just`, and one small file per syntax
form. The `just_recipes` tests compare the library's own parser with the
reports, so they need no `just`. After editing a file there, rewrite the
reports with `python3 -I evidence-client/tests/fixtures/just/capture.py`.
[input-routes.md](input-routes.md#what-a-recipe-runs) explains the parser.

## Checking for drift

Run the checks after changing anything under `scripts/ci/`:

```sh
just fixtures-check    # from evidence-client/
```

A difference means the Python's behavior changed. Either the change is
intended, and the corpus is regenerated in the same change, or it is a
regression. The generators need a POSIX host with Python 3 and Git, and the Just reports
need `just`; the
qualification generator takes a few minutes because it runs five test
suites, and the differential replay about two minutes.

## What the `l1` suite enforces

The corpora are read by the library's `fixture_corpora` tests, which need no
Python:

- every file a manifest names exists, and every file on disk is named, so a
  partial copy or stray edit fails;
- every content-addressed reference in a qualification case (Git object
  lists, file snapshots, report blobs, large values) resolves.

The qualification corpus's own `README.md` documents its case format, its
Git object format, how to rebuild a case's repository, and which behaviors
the Python suites do not cover.
