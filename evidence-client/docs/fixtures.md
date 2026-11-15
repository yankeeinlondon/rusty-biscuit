# Frozen behavior corpora

The library replaces Python code in `scripts/ci/` and a TypeScript contract
port. Before any of that code changes, its current answers are frozen as
fixtures under `evidence-client/tests/fixtures/`. The Rust port is correct
when it gives the same answers for the same inputs.

There are two corpora:

| Corpus | Freezes | Regenerate / check |
| --- | --- | --- |
| `parity/` | canonical JSON bytes, SHA-256 identities, the v2 receipt adapter, strict-loader refusals, and every validator problem string from `schema.py`, `observation_notes.py`, and `hosted_observations.py` (268 cases) | `python3 -I evidence-client/tests/fixtures/capture_parity.py [--check]` |
| `qualification/` | real calls the Python qualification code made while its test suites ran: arguments, answers, the Git objects read, the files visible, and callback answers (1365 cases) | `python3 -I evidence-client/tests/fixtures/qualification/capture.py [--check \| --replay]` |

`hosted-cell/` is a single hosted cell's observation, completion record,
expected listing, and JUnit report, kept as an input fixture.

## Checking for drift

Run both checks after changing anything under `scripts/ci/`:

```sh
just fixtures-check    # from evidence-client/
```

A difference means the Python's behavior changed. Either the change is
intended, and the corpus is regenerated in the same change, or it is a
regression. Both generators need a POSIX host with Python 3 and Git; the
qualification generator takes a few minutes because it runs five test
suites.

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
