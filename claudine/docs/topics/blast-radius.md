# Blast Radius: What a Change Can Affect

`claudine blast-radius` answers "what can this change affect?" for the Git
checkout you run it in. It compares the working tree with a base commit and
reports:

- the files and declarations that changed, and which package owns each one;
- which tests to run, in three brackets from nearest to widest;
- which documents may need an edit, including documents that name the
  changed code in a `blast-radius` frontmatter list;
- how much of the repository each search actually covered.

It starts no build and runs no test. `claudine blast-radius select-tests`
goes one step further: it asks nextest which of the proposed tests exist in
the current build and prints the exact slices to run, still running none of
them.

```sh
claudine blast-radius                       # this branch's work (against the default branch)
claudine blast-radius --base head           # uncommitted changes only
claudine blast-radius --base main --json    # one JSON report, for scripts and agents
claudine blast-radius select-tests          # the exact bracket 1 slices for this build
```

The report is the same version 1 data that Darkmatter's `blast_radius()`
expression function returns. Every field, value, and ordering rule is
described in
[The Repository Blast-Radius Report](darkmatter/docs/topics/blast-radius-report.md);
this page covers the command and the workflow around it.

## Options

| Option | Default | Meaning |
| --- | --- | --- |
| `--base <BASE>` | `default` | What to compare with: `head` (uncommitted changes), `upstream` (the merge base with the branch's upstream), `default` (the merge base with `origin/HEAD`'s target), or any local ref, tag, or commit. Nothing is fetched. |
| `--depth <N>` | `2` | How many reference steps to follow from each changed declaration toward a test. A whole number of at least 1. |
| `--document-root <DIR>` | the default roots | Scan `DIR` for documents instead of the default roots. Repeatable. `./docs` starts at the directory you ran the command in; `docs` starts at the checkout root. |
| `--no-documents` | | Scan no documents. Conflicts with `--document-root`. |
| `--json` | | Print the report as one JSON document instead of the human view. |

`select-tests` takes the same `--base`, `--depth`, `--document-root`, and
`--no-documents` options, written after `select-tests`. It always prints
JSON, so it takes no `--json`.

The default document roots are the root `docs/` folder and `README.md`,
`.claude/skills/`, and the `docs/` folder and `README.md` of every package
area.

## Reading the human report

Without `--json` the report is printed in the order you would act on it:
the pinned base, the changed packages, coverage, the three brackets, then
documents and findings. Redirected to a file or pipe, it is plain text and
never wrapped, so a filter is never split across lines.

This is the report for a small workspace of three packages, each with a
`justfile` in its area folder: `sig` changed the signature of its exported
`api`, `other` changed a function body, and `app` edited the integration
test that calls `api` and a fixture another of its tests reads:

```text
Blast radius against `head` at commit `f889e1f77026972847fb11f0d3694e2261c8ec79`

Changed packages
• `app` (`app/lib/Cargo.toml`, area `app`)
• `other` (`other/lib/Cargo.toml`, area `other`)
• `sig` (`sig/lib/Cargo.toml`, area `sig`)

Coverage
• limited references search of `app/lib/Cargo.toml`: depth truncated
• skipped dependents search of the repository: outside repository

Bracket 1: tests of the changed symbols
• `app` (`app/lib/Cargo.toml`, area `app`): proposed, narrowed
    - launch directory `app/`
    - distance 0, changed test (`app/lib/tests/it.rs`): `just test-slice` from `app/`: `package(=app) & kind(test) & binary(=it) & test(=app_calls)`
    - file read (`app/lib/tests/it.rs`): `just test-slice` from `app/`: `package(=app) & kind(test) & binary(=it) & test(=reads_the_fixture)`
• `other` (`other/lib/Cargo.toml`, area `other`): proposed, narrowed
    - launch directory `other/`
    - distance 1, established (`other/lib/src/lib.rs`): `just test-slice` from `other/`: `package(=other) & kind(lib) & binary(=other) & test(=tests::total_works)`
• `sig` (`sig/lib/Cargo.toml`, area `sig`): proposed, narrowed
    - launch directory `sig/`
    - distance 0, changed test (`sig/lib/src/lib.rs`): `just test-slice` from `sig/`: `package(=sig) & kind(lib) & binary(=sig) & test(=tests::api_works)`
    - distance 1, established (`sig/lib/src/lib.rs`): `just test-slice` from `sig/`: `package(=sig) & kind(lib) & binary(=sig) & test(=tests::helper_works)`

Bracket 2: changed packages
• `app` (`app/lib/Cargo.toml`, area `app`): proposed, full package
    - launch directory `app/`
    - shared interface changed
• `other` (`other/lib/Cargo.toml`, area `other`): proposed, full package
    - launch directory `other/`
    - shared interface unchanged
• `sig` (`sig/lib/Cargo.toml`, area `sig`): proposed, full package
    - launch directory `sig/`
    - shared interface changed

Bracket 3: dependents
• `app` (`app/lib/Cargo.toml`, area `app`): skipped, narrowed (covered by full run)
    - launch directory `app/`
    - distance 1, resolved (`app/lib/tests/it.rs`): `just test-slice` from `app/`: `package(=app) & kind(test) & binary(=it) & test(=app_calls)`

Documents
• `docs/sig.md`
    - link `../sig/lib/src/lib.rs` at line 9 column 21, matches `sig/lib/src/lib.rs`

Findings
• `blast-radius/uncheckable-entry`: The `blast-radius` entry `api` could not be checked: the scope it is looked up in has no symbol coverage, so the report treats it as unchecked.
  Write the entry as `path#Name` to name the file that declares it. (`docs/sig.md` line 3)
• `blast-radius/missing-symbol`: The `blast-radius` entry `sig/lib/src/lib.rs#gone` names no declaration in `sig/lib/src/lib.rs`, at the base or in the working tree. Correct the name, or remove the entry. (`docs/sig.md` line 4)
```

- **Brackets.** Bracket 1 lists, for each package that runs in full,
  its tests that the changes reach, nearest first (`distance 0` is a changed
  test; `file read` is a test that reads a changed file). Bracket 2 runs each
  changed package in full, adds the tests of other packages that read a
  changed file, and says whether its shared interface (its
  "seam") changed. Bracket 3 lists the packages that depend on a changed
  seam; here `app` already runs in full, so its bracket 3 entry is skipped.
  After its tests, an entry lists the code that uses the changed interface
  and that none of those tests reaches:

  ```text
  • `app` (`app/lib/Cargo.toml`, area `app`): needs review, narrowed (no trusted selector)
      - launch directory `app/`
      - use in `start` (`app/lib/src/lib.rs` line 2)
  ```

  A use that ends with `names something that is gone` calls an item the
  change removed or made private.
- **Filters.** Each placed test carries a nextest filter, shown beside the
  launch directory: the folder whose `justfile` runs that package's tests.
  Pass the filter to `just test-slice` from there, as one argument. Where no
  such `justfile` exists, the line says so and shows the bare nextest
  filter.
- **Findings** are problems with authored `blast-radius` entries, located at
  the document line. In `--json` each finding is a Darkmatter diagnostic
  record, which carries the time it was made (`at`), so two runs over the
  same change differ only in those timestamps. The `api` entry above is unchecked because `docs/sig.md`
  sits outside every package area, where only a `path#Name` entry can be
  looked up.

## What needs a person

The report never hides what it could not decide. Before relying on it,
read these parts:

| Where | What to do |
| --- | --- |
| an entry with status `needs_review` | Decide by hand. `no_trusted_selector`: the package reads a changed file or uses a changed interface, but no runnable test was found for it; start from the uses listed under the entry, then find and run their tests, or run the package in full. `evidence_incomplete`: a lockfile or workspace manifest change could not be attributed, a seam could not be settled, or the search for uses was incomplete or found only a matching name; run the package in full. |
| a candidate shown as `not runnable (…)` | The test was reached but has no runnable placement (for example a custom harness). Run it by its target. |
| a `name_only` candidate | Reached only by a matching name. It is a lead, not a proof; include it. |
| `Coverage` lines other than `outside repository` | That stage did not search the whole scope named, so an empty list there means "not searched", not "nothing found". A `depth truncated` search can be widened with `--depth`. |
| a changed file with `grammar_unavailable` analysis (in `--json`) | This build has no grammar for its language, so its declarations were not compared. |
| `Findings` | Fix or remove the `blast-radius` entry named. |
| `Documents` | Read each listed document and decide whether it needs an edit. Nothing is rewritten for you. |

The `dependents search of the repository: outside repository` line is
always present: consumers outside this checkout are never searched.

## Selecting the built tests

A report names tests by their source: package, Cargo target, and test path.
Whether those tests exist in the build you are about to run is a question
only nextest can answer. `select-tests` asks it:

```mermaid
flowchart LR
    report["Report<br/>(bracket 1 candidates)"] --> rank["Rank: nearest first"]
    rank --> list["List each launch directory once<br/>just test-slice … --list-json"]
    list --> match["Match candidates to built tests"]
    match --> budget["Count against one budget<br/>(BISCUIT_SLICE_MAX_TESTS, default 200)"]
    budget --> plan["Slice plan (JSON)"]
```

1. It builds the report, then ranks bracket 1's candidates nearest first:
   by distance, file reads last, then by proof from `changed_test` to
   `name_only`.
2. For each launch directory it lists the union of the candidates'
   binaries once, through `just test-slice '<filter>' --list-json`. That
   builds what `just test` builds and lists the tests; it runs nothing.
3. It matches each candidate to the listed tests, and counts every test
   once, however many candidates reach it.
4. It takes tests in rank order until the budget is full, and leaves out the
   rest. The budget is one budget for the whole change, across every package
   area.

The budget counts tests, not candidates. One candidate can stand for many
tests (a parameterized test, or a whole test binary), and it can be partly
selected: its tests are taken in the order nextest lists them until the budget
is full. With the default budget of 200:

| The change reaches | Selected | Left out (`overflow`) |
| --- | --- | --- |
| one parameterized test with 214 cases | 200 of its cases | 14 |
| 130 tests in one package area, then 130 farther ones in another | all 130 of the first and 70 of the second | 60 |

The plan for the report above is one JSON document. Each launch directory
gets one filter naming every selected test exactly, or several when one would
be too long to pass as an argument:

```json
{
  "version": 1,
  "limit": 200,
  "total_reached": 5,
  "selected": 5,
  "overflow": 0,
  "cutoff_rank": null,
  "areas": [
    {
      "launch_directory": "app",
      "filters": [
        {
          "filter": "(binary_id(=app::it) & (test(=app_calls) | test(=reads_the_fixture)))",
          "expect_count": 2,
          "cases": [
            {
              "binary_id": "app::it",
              "test": "app_calls",
              "rank": 1,
              "witness_kinds": [
                "changed_test"
              ]
            },
            {
              "binary_id": "app::it",
              "test": "reads_the_fixture",
              "rank": 5,
              "witness_kinds": [
                "file_read"
              ]
            }
          ]
        }
      ]
    },
    {
      "launch_directory": "sig",
      "filters": [
        {
          "filter": "(binary_id(=sig) & (test(=tests::api_works) | test(=tests::helper_works)))",
          "expect_count": 2,
          "cases": [
            {
              "binary_id": "sig",
              "test": "tests::api_works",
              "rank": 2,
              "witness_kinds": [
                "changed_test",
                "reference"
              ]
            },
            {
              "binary_id": "sig",
              "test": "tests::helper_works",
              "rank": 4,
              "witness_kinds": [
                "reference"
              ]
            }
          ]
        }
      ]
    },
    {
      "launch_directory": "other",
      "filters": [
        {
          "filter": "(binary_id(=other) & test(=tests::total_works))",
          "expect_count": 1,
          "cases": [
            {
              "binary_id": "other",
              "test": "tests::total_works",
              "rank": 3,
              "witness_kinds": [
                "reference"
              ]
            }
          ]
        }
      ]
    }
  ],
  "absent_selectors": [],
  "unavailable": [],
  "listing_errors": []
}
```

Run each filter from its launch directory with its expected count:

```sh
cd sig
just test-slice '(binary_id(=sig) & (test(=tests::api_works) | test(=tests::helper_works)))' --expect-count=2
```

`--expect-count` makes the slice run nothing if the build changed since the
plan was made and the filter now selects a different number of tests (see
[Running a slice while you work](docs/testing-strategy.md#running-a-slice-while-you-work)).

| Field | Meaning |
| --- | --- |
| `total_reached` | distinct runnable tests every listed candidate reached |
| `selected` | tests in `areas`, never more than `limit` |
| `overflow` | reached tests the budget left out; bracket 2's full package runs cover them |
| `cutoff_rank` | the rank of the first test left out, or `null` when everything fit; the candidate at that rank may be partly selected |
| `absent_selectors` | placed candidates the build does not have: `binary_not_listed`, `binary_not_built`, or `no_runnable_case` (only ignored tests, or none that the L1 filter keeps) |
| `unavailable` | candidates that could not be listed or named exactly: `unlistable` (no launch directory), `unplaced`, `incomplete_selector`, `ambiguous_runner_identity`, `filter_too_long`, `listing_failed`, `listing_invalid` |
| `listing_errors` | a listing nextest printed that could not be read, with the registered code `blast-radius/listing-invalid`, a `reason`, and the JSON pointer of the bad value; no test of that launch directory is selected |

An absent or unavailable candidate is not a pass: run it some other way, or
rely on bracket 2's full run of its package.

## Exit status

| Code | When |
| --- | --- |
| `0` | A report (or slice plan) was printed. Limited coverage, `needs_review` entries, findings, and absent selectors are all part of a report and still exit `0`. |
| `1` | No report could be produced, or stdout could not be written. The registered error and its code are printed on stderr, and stdout is empty. |
| `2` | The command line is unusable (for example `--depth 0`, an empty `--base`, `--document-root` with `--no-documents`), or `BISCUIT_SLICE_MAX_TESTS` is not a positive decimal integer. Nothing is compared or listed. |

The errors behind exit `1` are registered codes with a snake_case `reason`:

| Code | When |
| --- | --- |
| `blast-radius/no-checkout` | The launch directory is not inside a Git checkout. |
| `blast-radius/invalid-base` | `--base` selects no local commit (for example `unresolved_reference`, or `no_upstream` for `upstream` on a branch without one). |
| `blast-radius/git-observation-failed` | Git could not be read (a bare repository, unresolved merge conflicts, …). |
| `blast-radius/invalid-document-root` | A `--document-root` is not an existing directory inside the checkout. |

```text
$ claudine blast-radius --base no-such-ref
Error: The base no-such-ref does not select a local commit: it names no local object, and nothing is fetched.

Supply an existing local ref as the base, such as head, a local branch, or a commit hash; fetch first when the ref you want lives only on a remote. (blast-radius/invalid-base)
```

## Naming code in a document

A document can declare the code it describes in a `blast-radius`
frontmatter list. When that code changes, the report lists the document
with a `declared_symbol` or `declared_path` reason, and every entry is
checked on every run, even when nothing changed:

```yaml
---
blast-radius:
    - UserEvent                                          # a name in this document's package area
    - UserEvent::title                                   # a qualified name
    - darkmatter/lib/src/user_events/record.rs#UserEvent # one declaration in one file
    - darkmatter/user-events/**/event.md                 # a glob
    - ./examples.md                                      # a path beside this document
---
```

Claudine registers the schema for this list with Darkmatter, so `md`, DMLS,
and Claudine validate it in any Markdown document, and the editor suggests
the public names of the document's package (see
[The `blast-radius` list](./schemas.md#the-blast-radius-list)). The entry
forms and findings are described in
[Documents](darkmatter/docs/topics/blast-radius-report.md#documents).

A document can also compose the report itself. When the report cannot be
produced, composition stops with the same registered code the command
prints, and a lifecycle `failure` handler can match it on `err.code`:

```markdown
---
blast-radius:
    - darkmatter/lib/src/blast_radius/report.rs#BlastRadiusReport
report: "{{ blast_radius({base: 'main', document_roots: []}) }}"
failure:
    - when: "err.code == 'blast-radius/invalid-base'"
      then:
          - warn: "Base {{ err.detail.requested }} is not a local commit ({{ err.detail.reason }})."
---

{{ length(report.changes) }} files changed since `main`.
```

## Related pages

- [The Repository Blast-Radius Report](darkmatter/docs/topics/blast-radius-report.md):
  every field of the report, the bracket and seam rules, documents, and
  coverage
- [Blast Radius in one package](tree-hugger/docs/blast-radius.md): `hug
  blast-radius`, the package-level report the bracket 1 search is built on
- [Grammar Tiers](tree-hugger/docs/grammar-tiers.md): which languages a
  build can compare
- [Running a slice while you work](docs/testing-strategy.md#running-a-slice-while-you-work):
  `just test-slice`, `--list-json`, and `--expect-count`
