# Comparing verifier decisions on real evidence

The Rust verifier has to decide this repository's real evidence the way the
retired Python verifier decided it. The differential fixture checks that. It holds a frozen window of `main` with the Git notes recorded on it,
real plans, and the frozen decisions the Python made over them. A Rust test imports
the same notes into an in-memory bucket, evaluates the same plans, and
compares the results. Every difference is either an expected change, with
its cause written down, or a defect. A defect fails the test.

The comparison passes when `report.json` lists zero unexplained differences
and every expected change it lists is still observed.

## What the fixture holds

Everything lives in `evidence-client/tests/fixtures/differential/`:

| File | Holds |
| --- | --- |
| `objects.pack` | the Git objects of a 369-commit window of `main`, the six note refs `refs/notes/{ci-local,ci-remote}/{macos-latest,windows-latest,wsl2-ubuntu}` as they stood at capture, the report and proof files those notes cite that were still on the capturing host, and the plans |
| `manifest.json` | the window, the refs, which note is on which commit, which report directories and files existed, the scenarios, and the Git blob ID of each `scripts/ci` module the Python verifier imported |
| `python.json` | the Python's decisions for each scenario, plus the gate-input identities it computed for each evaluated cell |
| `expected/<class>.json` | the expected changes, one file per class |
| `report.json` | the machine-readable result: per-dimension counts, every expected change observed, and every unexplained difference |
| `capture.py`, `classify.py` | the report and expected-change writers (standard-library Python, POSIX hosts) |

The Python verifier is deleted, so the objects, manifest, and Python decisions
are fixed. `capture.py` can recapture them only from a checkout that still has
that Python, such as `41df3cce5`.

### Scenarios

Each scenario is one plan decided at one commit, and each has its own L1
test in `evidence-client/lib/tests/l1/differential.rs`:

| Scenario | Plan | Head |
| --- | --- | --- |
| `main-tip-{terminal,claudine,workspace,models}` | the retired Python planner over one group of changed files, as a pull request touching them gets | `main`'s tip at capture |
| `merge-146-{terminal,claudine,workspace,models}` | the same four plans | the head of pull request 146, which Windows runs failed on |
| `main-tip-nightly` | a nightly plan with full-scope coverage anchors; certifications are written over it | `main`'s tip |
| `main-tip-pruned` | the `models` plan | `main`'s tip, with every stored report file removed but its directory kept |

The changed files are split into four groups so each scenario test stays
under 5 seconds. A nightly plan selects the whole workspace, so its Rust side
evaluates only the `models` packages' cells. The test also fails if the
Python accepted or blocked any cell outside them.

### Dimensions

The test compares these dimensions:

| Dimension | Key | Value compared |
| --- | --- | --- |
| `accepted` | cell (`package/environment/gate`) | the origin of the accepted evidence (`local`, `prior-local`) |
| `selected` | cell both sides accepted | the observation ID, or `legacy` for a version-1 receipt |
| `rejections` | cell, rejection code, and the evidence it names (`observation <id>` or `on <commit>`) | how many times it is reported |
| `conflicts` | cell | whether a `conflicting-evidence` rejection names it |
| `blockers` | cell | the sentence naming the blocking evidence (`inherited_blockers`' input) |
| `scope` | cell | `reuse` or `execute` once accepted cells are applied to the plan |
| `certification` | environment | the coverage-anchor certification document, without `plan_identity` |

A rejection that names no cell of the plan concerns evidence the plan does
not ask about, so it is not compared.

## Running the check

From `evidence-client/`:

```sh
just differential-check
```

It runs the `differential::` tests, which need no Python. Each takes under 2
seconds.

The same tests run in the normal suite. They fail when a difference has no
expected-change entry, when an entry is no longer observed, or when the
computed counts differ from `report.json`.

## Rewriting the report

```sh
just differential-report   # reclassify and rewrite report.json from the checked-in fixture
```

```mermaid
flowchart LR
    A[(objects.pack, manifest.json,<br/>python.json)] --> B[differential tests<br/>with EVIDENCE_CLIENT_DIFFERENTIAL_OUT]
    B -->|one section per test| C[classify.py]
    C -->|expected/*.json| D[differential tests again]
    D -->|sections| E[capture.py --report]
    E --> F[report.json]
```

`classify.py` rewrites `expected/` from scratch on every run. It writes an
entry only when the fixture proves one of the causes below, and it leaves
every other difference unexplained. A difference it cannot explain is a
defect in the Rust code. Fix the code. Do not hand-write an entry for it.

## Reading `report.json`

```json
{
  "schema": "differential-report/v1",
  "fixture": {"main_tip": "ffd10072…", "manifest_sha256": "…", "python_sha256": "…"},
  "sections": {
    "merge-146-claudine": {
      "dimensions": {"accepted": {"compared": 2, "agreed": 0, "expected": 2, "unexplained": 0}, "…": {}},
      "expected_changes": [{"class": "durable-blob-availability", "dimension": "accepted",
                            "key": "claudine-cli/macos-latest/L1",
                            "python": {"origin": "prior-local"}, "rust": null}],
      "stale_expectations": [],
      "unexplained": []
    }
  },
  "totals": {"dimensions": {"…": {}}, "expected_changes": 78, "stale_expectations": 0, "unexplained": 0}
}
```

- `fixture` ties the report to the exact `manifest.json` and `python.json`
  it was computed from. The guard test fails if either file changes without
  a new report.
- Each section is one test's comparison. For each dimension it gives
  `compared` (keys either side decided), `agreed`, `expected` (differences
  matched by an expected-change entry), and `unexplained`.
- `expected_changes` lists each matched entry with both sides' values.
  `unexplained` lists every other difference, and `null` means that side
  decided nothing for the key.
- `totals` sums every section. A passing report has `unexplained` and
  `stale_expectations` at `0`.

## What counts as an expected change

A difference is expected only when the transport changes what a verifier
can read. Each class has a file in `expected/`. The file holds the
justification and one entry per difference, and each entry has a `why`
built from fixture facts:

| Class | Cause | Effect on decisions |
| --- | --- | --- |
| `durable-blob-availability` | The Python accepts a host-dir report on provenance when its directory is not on the verifying host, and refuses one whose directory exists but whose file is gone. The import copies the bytes it can read into the bucket and marks the rest unavailable. | A report whose directory was absent at import is accepted by the Python and refused by Rust; a report the import stored and that was later pruned is refused by the Python and accepted by Rust. |
| `identity-keyed-lookup` | The import files each observation under its own commit's gate-input identity and exact tree, and a head's lookup reads only the head's keys. The Python reads every annotated ancestor's note and rejects each observation it cannot use. | Only rejection diagnostics differ, for evidence both verifiers refuse: the Python's gate-input identities for it differ from the head's. |

For example, `merge-146-claudine` expects this `accepted` difference:

```json
{
  "scenario": "merge-146-claudine", "dimension": "accepted",
  "key": "claudine-cli/macos-latest/L1",
  "python": {"origin": "prior-local"}, "rust": null,
  "why": "the Python accepted observation 386e81585153 on provenance because /Users/…/f8f47c83…/macos-latest is not on the capturing host; the import stored no bytes, so Rust refuses it as unretained"
}
```

The pass was recorded on another machine, and its report directory exists
only there. The Python trusts the recorded provenance. The import cannot
copy bytes it cannot read, so the bucket holds no proof and Rust schedules
the cell. The `scope` entry for the same cell follows from this one.

These causes do not count as expected changes:

- a qualification difference with no proven cause, even when the Rust
  answer looks better;
- an import that keeps an older observation where the Python's newest
  passing one would qualify. That is a defect in the import's lane
  selection, and the import is fixed.

Two other causes are expected by design but produce no difference in this
window:

- **Import rules.** Commits of open pull requests are not imported, and an
  observation is kept only when it is its lane's newest result or an
  unresolved failure.
- **Squash and rebase promotion.** A rewritten merge whose evidence the
  Python cannot see is not part of the window; promotion is covered by its
  own tests ([promotion.md](promotion.md)).
