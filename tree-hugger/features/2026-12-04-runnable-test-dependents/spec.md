---
kind: feature
created: 2026-12-04
status: draft-spec
area: tree-hugger
owner: Ken Snyder <ken@ken.net>
needs-rulings: false
reviewed: false
implemented: false
related:
    - 2026-12-04-blast-radius
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# Blast radius: report the tests a change reaches, as runnable names

## Why this exists

`hug blast-radius` lists the declarations a change touched and what depends
on them. An agent wants the next step: which tests to run. The report
narrows the tests today, but a caller cannot turn it into a test run without
re-deriving facts tree-hugger already holds.

This is one change, done together because all three parts add to the same
dependent entry of the report and none is useful alone. It is the first
piece of `2026-12-04-blast-radius`, the Claudine command that will consume
it.

## What a run shows today

Measured on 2026-12-04 in `darkmatter/lib`, against the commit before the
final phase of `2026-11-30-log-entries` closed (129 files changed), with
`--depth 2`:

| Measure | Result |
|---|---|
| Changed declarations | 412 (216 modified, 165 added, 12 removed, 19 file-level) |
| Exported signature changes outside test code | 2 |
| Exported additions and removals outside test code | 15 |
| Dependent references | 4,619, from 1,828 distinct owners in 279 files |
| Owners in test code (judged by path) | about 1,200, of roughly 7,100 tests in the package |
| References with no owning declaration | 458 |
| Time, `--count` only | 5 s |
| Time, with dependents | 48 s first run, 29 s second run (1,117 files searched) |

The report narrows the tests, but it cannot be turned into a test run
without work a caller should not have to do:

1. **A dependent is not marked as a test.** Its owner carries an ID, a name,
   a qualified name, and a kind. A full record has `visibility.is_test`, but
   that means "test-only code": a fixture helper and a test both have it.
2. **Many dependents cannot be run.** Owners such as
   `reported_codes::report_for` and `Fixture::view` are helpers; the tests
   that call them are what matters. A tenth of the references have no owner
   at all.
3. **The name is not one nextest accepts.** The report gives
   `reported_codes::report_for` in `darkmatter/lib/tests/l1/findings.rs`.
   Nextest needs the package, the binary, and the path from the crate root:
   `findings::reported_codes::pending_section_target` in binary `l1` of
   package `darkmatter`.

## What changes

1. **Mark runnable tests.** A declaration is a runnable test when it carries
   `#[test]` or a test attribute macro (`#[tokio::test]`, `#[rstest]`, and
   the others in use in this repository). This is a new fact beside
   `is_test`, and both appear on a dependent's owner.
2. **Follow callers to runnable tests.** For each changed declaration the
   report lists the runnable tests that reach it, each with its distance and
   the weakest proof tier on the path. `--depth` bounds the walk, as it does
   today.
    - a `use` line with no owner is ignored; the uses it enables are reported
      themselves
    - any other reference with no owner selects every runnable test in its
      file
    - a test whose final name comes from macro expansion (an `rstest` case)
      is reported as a name prefix
3. **Report each test as nextest names it.** tree-hugger's Rust resolver
   already builds one module tree per crate root from `Cargo.toml`. Each
   runnable test is reported with its package, its target (kind and name),
   and its path from that crate root, which together form the filter
   `package(darkmatter) & binary(l1) & test(=findings::reported_codes::pending_section_target)`.
    - a file reached by several targets yields one entry per target
    - a file no crate root reaches, or one behind a conditional `#[path]`,
      is reported as unplaced with the reason, never dropped

tree-hugger reports every test it reaches, with its distance and tier. It
does not decide which of them to run: where to cut is the consumer's choice,
so that can change without a tree-hugger change. It also does not check the
names against a build; a consumer compares them with the package's nextest
listing and reports any that match no test (a feature-gated test, for
example).

The listing, `--json`, and `--jsonl` all carry the new facts, and
`tree-hugger/docs/blast-radius.md` and `tree-hugger/docs/cli.md` describe
them.

## Tests

- A fixture package with a helper, a `#[cfg(test)]` module, an integration
  test binary whose `main.rs` declares its modules, a `common` module
  shared by two binaries, an `rstest` case, and a file no crate root
  reaches.
- For each, the reported package, target, and path equal the name `cargo
  nextest list` prints for that fixture.
- A helper called by two tests reports both tests and not itself.
- A `name_only` step on a path makes the test's tier `name_only`.

## Non-goals

- References from other packages. The search stays inside one package.
- Storing resolved references. The second run above still took 29 s with
  every file's analysis cached, so this is the next performance question,
  but it does not block correct output.
- Languages other than Rust.
