# Changed test inputs and test code

This page explains how CI in this repository decides what to run when a change
touches a file that is not source code — a Markdown document, a YAML schema, a
JSON fixture — or [only the code of tests](#when-only-test-code-changed), and
when a run on a developer's machine may stand in for a CI
run. It also covers the sibling rule for a shell script that is registered as a
[maintenance script](#registered-maintenance-scripts): a change to one runs that
script's own checks instead of its package's Rust work. It assumes you know CI
and Rust, not this repository.

## Background: CI runs what the change touches

This is a Rust workspace of several dozen packages, and a full build and test
of all of them takes hours. So CI does not run everything on every change. A
planner (`ci-planner`) reads the diff and schedules work per
package, per operating system, per test tier. Each unit of work is a **cell**,
identified by `{package, environment, gate}` — for example
`darkmatter / ubuntu-latest / L1`, where L1 is the fast, in-process test tier.
The planner writes its decision as one JSON document, the **plan**, which every
later CI job reads instead of deciding anything again.

The planner selects packages by *source*: a changed `.rs` file (or another
code suffix) selects the package whose directory holds it and
[every other package that compiles it](#a-file-that-a-package-compiles), unless
[only tests compile it](#when-only-test-code-changed). Everything else — docs,
manifests, lockfiles, fixtures — selects nothing, unless code reads it. That rule is what keeps CI
affordable: a typo fix in a README does not rebuild and retest a package. A
shell script inside a package's directory counts as source, so it selects that
package's whole Rust workload unless it is
[registered](#registered-maintenance-scripts).

## The problem this solves

Some tests read files by path at run time. One darkmatter test, for example,
opens three documents and asserts that they still describe a rule the same way
the code implements it. When those documents were edited, moved, and one of
them deleted — in three documentation-only commits — the planner scheduled
nothing each time. Neither CI nor the local pre-push check ran the test, and it
went red on `main`, where it was found only by a manual full run.

This was not rare. Replaying `main`'s history since 2026-08-01, 32 of 62
merges changed a non-source file that some test of an unselected package
reads. Those tests simply did not run.

## A file that a package compiles

A package's code is not always in the package's own directory. A test can
include a helper module of another package, and a library can embed a Markdown
document from `docs/`. When such a file changes, the package that compiles it
can break, so the planner selects that package too.

To find these packages, the planner follows every `mod`, `#[path]`,
`include!`, `include_str!`, and `include_bytes!` from the first file of each
Cargo target, both before and after the change
([Which targets compile a file](evidence-client/docs/input-routes.md#which-targets-compile-a-file)).
Both sides count, so removing an embed together with its file still tests the
package that had it.

Suppose the change is in the left column, and nothing else changed:

| Changed file | Who compiles it | What is planned |
|---|---|---|
| `alpha/tests/common/mod.rs` | the tests of `alpha`, and those of `beta` with `#[path]` | on a pull request, [the tests that use it](#when-only-test-code-changed) in both; on a push, both packages whole |
| `docs/guide.md` | the library of `beta`, with `include_str!` | `beta` as if its own source changed, on every event |
| `docs/guide.md` | a file the library of `beta` pulls in with `include!` | the same |
| `alpha/data/case.txt` | an example, benchmark, or build script of `alpha` | `alpha` as if its own source changed |
| `alpha/data/case.txt` | one test binary of `beta` | [one narrowed Linux cell](#what-a-changed-test-input-schedules) for `beta` |
| `README.md` | nobody | nothing |

This does not depend on the event. A push, a dispatch, and a pull request
find the same packages; only a pull request may then narrow the ones whose
*tests* alone compile a Rust file. A push that tests environments from
different earlier commits compares each environment with its own commit.
A full run asks nothing, because it plans every package anyway.

Some includes cannot be followed, because their path is computed:

| Written in shipped code | A change to `alpha/data/table.txt` |
|---|---|
| `include_str!(concat!(env!("OUT_DIR"), "/table.txt"))` | selects `alpha`: the ending names a file like it |
| `include_str!(env!("TABLE"))` | selects nothing by itself, or every document would select `alpha`; the planner names the include on stderr |

If Git cannot supply the base commit's files, only the packages that compile
the file after the change are found; if it cannot supply the changed commit's,
only the package directories decide. Either way the planner says so on stderr and
[does not share the plan](ci-planner/docs/plan-reuse.md#miss-reasons)
with other runs.

## How the tests that read a file are found

The planner derives the mapping from source code; nobody maintains it. The
index (`ci-planner/lib/src/inputs/scan.rs`) walks each Cargo target the way the
compiler does — from its root file through every `mod` declaration — so it
knows each file's module path and whether it is test code. It then looks for
string literals that name repository paths, in exactly these forms:

- **Embedded:** `include_str!("…")` / `include_bytes!("…")`.
- **Joined onto a root:** `repo_root().join("docs/x.md")`,
  `manifest_dir!().join("tests/fixtures/x.json")`,
  `env!("CARGO_MANIFEST_DIR")`, or a name the same file binds to one of those
  (`let root = repo_root();`). `.parent()` steps are followed. A root-anchored
  directory counts as a read of every file under it.
- **A full repository path** written as a literal (for example in a table of
  documents a test walks), in a file that reads through a root somewhere.

An embed in a form this index does not read, such as
`include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/case.txt"))` or one in
a file pulled in with `include!`, is still found, because
[the compiled files](#a-file-that-a-package-compiles) are followed separately.
Which test uses it is then not known, so every L1 test of that binary runs.

Everything else is ignored on purpose. Tests write thousands of fixture files
into temporary directories using names like `.claude/skills/x/SKILL.md` or
`README.md`; counting those would schedule tests for every README edit. A path
built at run time (`format!`) is invisible to the index.

Two spellings look like reads but are not counted:

| Spelling | Why it is not a read | Write instead |
|---|---|---|
| `repo_root().join("docs")` | a single top-level directory is too coarse to say which file is read | the full path, `"docs/testing-strategy.md"` |
| `stage(&repo_root(), "docs/testing-strategy.md")` | a root call followed by `,` does not mark the file as reading through a root, so the literal beside it is ignored | `let root = repo_root();` then `stage(&root, …)` |

### The internal prompt folders are never test inputs

`prompts/`, `darkmatter/prompts/`, and `claudine/prompts/` hold the
repository's internal prompts. They are tools, they may be drafts or
deliberately broken, and CI never tests them. A change under one of them
schedules nothing, even where a test names the file
(`INTERNAL_PROMPT_PREFIXES` in `ci-planner/lib/src/tables.rs`).

Their tests are opt-in. Each package that has them declares a `prompt-tests`
feature, which no CI configuration and no `just test` recipe enables, and
`just test-prompts` runs them and reports failures without failing. The
release notes action's check of `prompts/release.md` is a separate Node file,
`.github/actions/draft-release-notes/prompt.test.ts`, that only that recipe
runs; the action's normal suite commits its prompts to temporary Git
fixtures. A test whose subject is a package's own behavior, and that only
needs a realistic prompt as input, reads a frozen copy instead: `tests/fixtures/frozen_prompts/`
holds it byte-for-byte at its repository-relative path, and the copy is
deliberately not kept in step with the live prompt.

| A test that… | Lives in | Reads |
|---|---|---|
| asserts what a prompt says or does (`prompts/implement.md` routes a reviewed case) | the package's opt-in `prompts` binary, or behind `#[cfg(feature = "prompt-tests")]` | the live prompt |
| proves package behavior using a prompt as input (a proxy target resolves a supplied partial) | its normal tier | `tests/fixtures/frozen_prompts/prompts/…` |

### Files a read document transcludes

A Markdown document can pull other files in with Darkmatter's `::file`
directive, and a test that composes the document reads those files too. The
planner follows the directives: when a changed file is transcluded by a
document some test reads, directly or through other documents, that test is
scheduled exactly as if it named the changed file.

```text
docs/_shared.md changed                                 (illustrative names)
  ← transcluded by docs/guide.md      (::file "./_shared.md")
    ← named by guide::guide_wording_holds
→ one narrowed L1 cell for that test, its reason naming docs/_shared.md
```

The search covers Markdown files in the changed file's top-level directory
(`docs/` for `docs/_shared.md`). A target is relative to the document, or to
the repository root when spelled `@…`; a target holding an expression
(`{{lessons_learned}}`) names no file until run time and is skipped. Only test
references carry over: a document embedded into shipped code holds its own
text, not the files it transcludes, so a transcluded file never becomes source
of the package that embeds the document.

Because the walk is exact, each reference resolves to a precise nextest test
identity: `binary_id(darkmatter::l1) & test(=schema_phase_validation::public_docs_…)`
for a literal inside a test function, or the whole binary,
`binary_id(darkmatter::l1)`, for one in a helper. The index does not know
which tests call a helper: a `pub` item, or a private one wrapped by a `pub`
one, can be called from any module of its binary. A module-scoped unit would
miss those callers, so a helper names its binary. The cost is a wider cell,
which runs every L1 test in that binary; the alternative was an L1 test that a
change to the file it reads would not run.

Only a reference an L1 test can reach gets a unit. Tier is read from the
test's path (`level2_`, `level3_`, `browser_`, `real_`, and `slow_` markers on
any segment), never from the binary's name: `biscuit-tui-cli::level2` holds
L1 tests. A helper gets no unit only when its binary can hold no L1 test.
A target whose `required-features` the package's CI `features` do not
enable gets no unit either, because the L1 cell never compiles it.

Some binaries show no L1 test in their source because a macro writes the tests.
The planner does not expand macros, so what a helper there selects depends on
how sure it is that an L1 test exists:

| The helper's binary holds | What runs | Why |
|---|---|---|
| a visible L1 test | the whole binary | the filter is sure to match something |
| only visible L2 tests, and `rows!(reads);`, where every rule of the binary's own `rows!` writes a plain `#[test]` | the whole binary | the macro is sure to write an L1 test |
| only visible L2 tests, and `other::cases!(reads);`, a macro from another crate | every L1 test of the package | the binary may hold no L1 test after all, and a filter that matches nothing fails its cell |
| only visible L2 tests, and no macro that could write another | nothing | no L1 test can reach the helper |

### How changed paths reach the planner

Every caller gives the planner the same three lists, derived from one
`git diff --name-status -z base head`:

| List | Holds | Read for |
|---|---|---|
| changed | every path the diff names, a rename's destination included | source ownership, the packages that compile it, and test inputs |
| deleted | the removed paths, a subset of changed | the same, and the change inventory and the archive-path guard |
| renamed from | a rename's old path, never in changed | the packages that compiled it, and tests that still name the file that moved away |

For example, a commit that deletes `gone.rs` and renames `old.md` to
`new.md` produces this NUL-delimited argument tail (`␀` marks each NUL):

```text
--deleted␀gone.rs␀--renamed-from␀old.md␀--␀gone.rs␀new.md␀
```

The tail always ends with `--` and the changed paths, so an empty diff is
still a well-formed `--␀`. Because each path is its own NUL-terminated record,
a path with a space or a newline, or one that starts with `-`, arrives
intact. `ci.yml` and `just ci-local` read the tail into the planner's argv;
the pre-push hook passes it as a file with `--arguments-file`, because a
large diff outgrows what one command line can carry. `just ci-local` diffs
the working tree against the merge base and adds untracked files to the
changed list; they are never deletions.

## Two reasons to run only some tests

A plan can limit a test cell to some of its tests for one of two reasons, and
the cell's `filter_kind` says which:

| `filter_kind` | Why only some tests run | Where such a cell may be planned | Whose run satisfies it |
|---|---|---|---|
| `test-input` | a file that is not source changed, and these tests read it | L1 on `ubuntu-latest` | a run on any host (see [below](#when-a-local-run-stands-in-for-ci)) |
| `test-code` | only test code changed, and these tests use it | L1, L2, or browser, on any environment | a run in the cell's own environment only |

A cell with both reasons is `test-code`, the stricter of the two.

The kinds differ in whose run counts because they ask different questions.
"Does this document still say what the test expects?" has one answer on every
operating system. "Does this changed test pass?" does not: the test is new
code, and it can behave differently on each one.

For example, this cell runs one test and every generated case of another in
the L2 tier on macOS:

```json
{"package": "sniff-cli", "environment": "macos-latest", "gate": "L2",
 "filter_kind": "test-code",
 "selectors": [
   {"binary_id": "sniff-cli::l2", "match": "exact", "test": "level2_help_renders"},
   {"binary_id": "sniff-cli::l2", "match": "family", "test": "level2_table_widths"}],
 "test_filter": "(binary_id(=sniff-cli::l2) & test(=level2_help_renders)) | (binary_id(=sniff-cli::l2) & (test(=level2_table_widths) | test(/^level2_table_widths::/)))"}
```

`selectors` is the decision and `test_filter` is the same decision spelled for
nextest. The three ways to select are described in
[Filter selectors](../../.github/ci/schemas/README.md#filter-selectors).

## When only test code changed

Editing an assertion cannot break anything the package ships, and it cannot
break the packages that depend on it, because neither compiles the test. So a
pull request that changes only test code runs the tests that use the change, and
Clippy. After the merge, `main` runs the package's whole Linux suite
([below](#what-the-merge-still-owes)).

For example, a pull request that edits one assertion in `darkmatter`'s tests
plans this, and nothing else for that package:

```text
darkmatter/ubuntu-latest/lint
darkmatter/ubuntu-latest/L1   only absent_property_contract::an_absent_property_is_a_null_whole_value
darkmatter/macos-latest/L1    only absent_property_contract::an_absent_property_is_a_null_whole_value
```

It has no browser tests, no compile check of examples and benchmarks, and no
compile check of the packages that depend on `darkmatter`.

### How the planner decides

```mermaid
flowchart TD
    A[A changed Rust file] --> B{Does only a test build<br/>compile it, before and<br/>after the change?}
    B -->|No, or not known| O[Ordinary: the whole package]
    B -->|Yes| C{Is the search able to<br/>account for the edit?}
    C -->|Yes| T[The tests that use it]
    C -->|No| D{Are the test binaries<br/>that compile it known<br/>and still there?}
    D -->|Yes| W[Every test of those binaries]
    D -->|No| O
    T --> J[Join the answers for each package]
    W --> J
    J --> P[One cell per package,<br/>environment, and tier]
```

Each edit is decided on its own, for each test binary that compiles the file,
and the answers are joined afterwards. So finding the test for one edit never
hides another edit nothing was found for.

Running only some tests applies only to a pull request's complete list of
changes. For a push, a full run, a release, and a list of paths that leaves out
a changed file, a package whose tests compile a changed file is planned whole.
For example, a push that changes a helper which the tests of `alpha` and `beta`
both include plans all of `alpha` and all of `beta`.

### What each kind of edit selects

Suppose the package `alpha` has a library, a test binary `tests/l1/`, and a
second one, `tests/level2/`, for terminal (L2) tests.

| Edit | What runs | Why |
|---|---|---|
| an assertion in the test `cases::three` | that test | it is the only thing that changed |
| the body of `common::four()`, which two tests call | both tests | the search follows calls from a changed helper, up to three steps |
| one case of a parameterized (`#[rstest]`) test | the test and all its generated cases | the case names are generated, so they are not known in advance |
| a test in `tests/level2/` | that test, in the L2 tier | the test's name and binary decide its tier |
| a `use` line, a deleted test, or a moved file | every test of `alpha::l1` | no single function changed, so there is nothing to follow |
| a helper no test is found to use | every test of `alpha::l1` | the search may have missed a caller |
| a helper that an attribute may use, as in `#[serde(default = "helper")]` or `#[case(helper(1))]`, or a constant in a format string, `"{LIMIT}"`, even when a test also uses it directly | every test of `alpha::l1` | a macro uses it there, and the search cannot tell which tests that reaches ([below](#uses-in-an-attribute-or-a-format-string)) |
| a test under `#[cfg(unix)]`, or one marked `#[ignore]` | every test of `alpha::l1` | naming a test that is not there would fail the cell on Windows |
| a `use` line in a binary that also holds `rows!(level2_draws);` | every test of that binary, and every L2 test of `alpha` | the macro may write an L2 test ([below](#tests-that-a-macro-writes)) |
| a file `beta`'s tests include with `#[path]` | the tests found in `alpha`, and every test of the binary in `beta` | the search covers one package's directory |
| `src/lib.rs`, even just its `#[cfg(test)] mod tests { … }` | the whole package, and a compile check of its dependents | the file also holds code that ships |
| a `.rs` fixture no target compiles | the whole package | nothing shows what it is for |
| the last file of a test binary, deleted | the whole package | the binary that held its tests is gone |

"Every test of `alpha::l1`" covers each tier the binary may hold a test of. It
leaves out the other tiers and the compile checks. A tier runs whole when none
of the binary's tests in it is certain to run on every system, for example
because they all have a condition, or because only a macro may write one. A
filter could then match nothing, which fails the cell.

#### Uses in an attribute or a format string

The search follows names written in code. A macro can also use a function that
is named only in the text of an attribute:

```rust
struct Config {
    #[serde(default = "default_count")]
    count: u32,
}
```

A test that parses a `Config` depends on `default_count()` without naming it.
So when `default_count()` changes, or a helper it calls does, the planner runs
every test of the binary, and the reason names the line:

```text
every L1 test of alpha::l1: the callers of `default_count` (alpha/lib/tests/l1/config.rs:3) are not all known: the attribute or format string at alpha/lib/tests/l1/config.rs:8 may use `default_count`
```

To run fewer tests, keep such helpers in the smallest test binary that needs
them. Names are compared as text, so giving a helper a name that no attribute
uses also avoids this. Which attributes are read, and the few uses that are still
missed, is listed in
[Deciding whether to trust a test list](../../tree-hugger/docs/blast-radius.md#deciding-whether-to-trust-a-test-list).

#### Tests that a macro writes

A macro can write tests, and the planner sees only the call:

```rust
macro_rules! rows {
    ($name:ident) => { #[test] fn $name() { /* … */ } };
}

rows!(level2_draws);    // an L2 test, by its name
```

When every test of a binary has to run, the planner reads the binary's files for
signs of such tests, and adds each tier they may be in. It only ever adds a tier
the package declares in `tiers`.

| In a file of the binary | Tiers added |
|---|---|
| a name or string starting with `level2_` or `browser_`, in the arguments of a macro called outside every function, or in the body of any `macro_rules!` | L2, or browser |
| a module named `level2_…` or `browser_…` | L2, or browser |
| a call, outside every function, of a macro this binary does not define, such as `other::cases!(one);` | L2 and browser, and L1 by the next row |
| a call of a macro that may write a test, outside every function and every module named for another tier | L1 |
| a test the search does not list: in a file from `include!` or from outside the package's directory, or with an attribute it does not know, such as `#[wasm_bindgen_test]` | the tier of its name |
| an `include!` or a module that cannot be followed | every declared tier |

A macro called inside a function adds nothing, and neither does one known to
write no test, such as `thread_local!`. The items inside `proptest!`, `cfg_if!`,
and `paste!` are read as if they were written directly. Writing the marker on
the module around a call, `mod level2_rows { rows!(draws); }`, keeps the macro
from adding L1.

### When a package never narrows

Two things keep a whole package on the ordinary path, and one makes its edits
widen to whole binaries. The plan, the run's report, and
`just ci-local --plan` name the file and line.

| What the plan says | Cause | What to do |
|---|---|---|
| ``may compile it outside its tests: …: `include!` has a computed path`` | shipped code includes a file the build script generates, and nothing shows what that file compiles | have the build script write data, and read it with `include_str!(concat!(env!("OUT_DIR"), "/table.txt"))`; the literal ending shows it is not Rust. `claudine/lib/build.rs` does this |
| ``it may use … in a way that cannot be followed: …: `include_str!` has a computed path`` | a test macro builds a path that could name a Rust file | end the path with a literal (`concat!("samples/", $name, ".yaml")`), which rules out every `.rs` file |
| `could not be searched completely: …: parsed only by recovering from a syntax error` | the Rust grammar does not understand a construct in the named file | rewrite the construct, or accept whole binaries |

If the search takes more than four minutes, or a commit's files cannot be read,
the planner plans ordinary scope for the entire pull request and does not share
that plan with other runs.

### What the merge still owes

A narrowed cell proves only the tests it ran. It never counts as the package's
whole suite, as a compile check, or as part of a release's proof. The plan
lists every ordinary cell it narrowed or left out in `reductions`, and the
packages whose Linux work that touched in `reduced_packages`.

After the merge, the push to `main` plans each of those packages' ordinary
Linux work again, even when the pull request passed on exactly the same files
([When a merge skips Linux](../topics/ci-cd.md#when-a-merge-skips-linux)).
Windows and WSL2 are planned whole, as for any merge. No push runs macOS, so a
macOS failure outside the selected tests is found by the next ordinary run of
the package there.

The search does not list the tests a macro writes. The pull request runs them
when an edit makes it run [every test of their binary](#tests-that-a-macro-writes).
When an edit selects only named tests, this push is what runs the macro's.

### Preview it

```sh
just ci-local --plan
```

prints, after the cells, what the change leaves out and why:

```text
Work narrowed for this change
  darkmatter
    L1 filtered on macos-latest, ubuntu-latest: test `absent_property_contract::…` of darkmatter::l1 changed (darkmatter/lib/tests/l1/absent_property_contract.rs:43)
    browser omitted on ubuntu-latest: no changed test code reaches the browser tier
    check omitted on ubuntu-latest: only test code changed, which no example, benchmark, or dependent compiles
```

## What a changed test input schedules

The index runs only for changed, deleted, or renamed-away files that are not
source, plus any source file a package declares as a `source-inputs` entry
(next section) or embeds in a test. For each reference it finds:

- **In shipped code** (an embed outside tests, including in an example, a
  benchmark, or a build script): the file is treated as that package's source
  and selected normally, with its lint, L1, and compile checks. For example, a
  change to an image that `src/lib.rs` embeds with `include_bytes!` plans the
  same work as a change to `src/lib.rs`.
- **In test code:** the package gets **one** L1 cell on `ubuntu-latest` whose
  `test_filter` names exactly the tests that read the file, or that has no
  filter when [only a macro may write them](#how-the-tests-that-read-a-file-are-found). No lint, no compile
  check, no other operating system, no dependent packages. If the plan already
  runs that package's whole L1 suite, nothing is added. If the package's own
  test code changed too, its Linux L1 cell runs the tests of both, and its
  cells on other systems run only the ones test code selected. If the package is also
  an unchanged dependent of a changed one, it is not compiled a second time in
  that package's dependents check: its own test build already compiles it
  against the change.

### Another package's source: `source-inputs`

Source is left out of the index on purpose. A source change already selects
its owning package, and many tests name other packages' source only to scan
it: guard tests that walk whole package directories. Indexing every source
path would attach those tests to most source edits. (Measured on 2026-09-24:
1,875 tracked source paths are named by some other package's test, almost all
through such directory scans.)

Some of those couplings are contracts, though. `tools/test-toolkit`'s kache
suites execute `scripts/kache-host.sh` and `scripts/kache-config-merge.py`,
which belong to `repo-deps`; a change to either script alone selected only
`repo-deps`, and the tests that prove the scripts' behavior did not run. The
reading package names such files in its own manifest:

```toml
[package.metadata.ci.tests]
source-inputs = ["scripts/kache-config-merge.py", "scripts/kache-host.sh"]
```

Declare only files a test opens *while it runs*. A test that compiles another
package's file, with `#[path]`, `include!`, or `include_str!`, needs no entry:
[the planner follows those](#a-file-that-a-package-compiles).

A change to a declared path is scanned like a changed test input, and only the
declaring package's references count. The declaration says *that* the
coupling exists; which tests read the file is still derived from source, so
each test must spell the path in one of the forms above. The planner refuses an
entry that is not source, does not exist, or is the declarer's own source.
A whole-workspace audit in the planner's L1 suite
(`every_declared_source_input_is_spelled_by_a_declarer_l1_test` in
`ci-planner/lib/tests/l1/workspace_audit.rs`) also fails when a declared path
is not spelled by at least one of the declarer's L1 tests, so a declaration
that no test reads is caught.

### A test of one Just recipe: `just-recipes`

A Just file holds many recipes, and a test often checks only one of them. By
the rules above, editing any recipe, or a comment, in the root `justfile` would
run every test that reads the file. A test can instead say which recipes it
examines. Then it runs only when a change alters what those recipes do:

```toml
# tools/test-toolkit/Cargo.toml
[[package.metadata.ci.tests.just-recipes]]
path = "justfile"
binary = "just_recipes"
test = "just_commit_is_deterministic_under_ci"
recipes = ["commit"]
```

| Field | What to write |
|---|---|
| `path` | the Just file a person runs `just` on, by its repository path. A recipe from a file it imports belongs to it too |
| `binary` | the test target the test is in, as in `cargo nextest run --test <binary>` |
| `test` | the test's full name inside that binary, modules included (`install::uses_locked`) |
| `recipes` | every recipe the test examines; at least one |

The planner compares the named recipes before and after the change, together
with everything they use: their dependencies, the recipes they call, the
variables they read, their attributes, and the file's settings. With the entry
above:

| Edit | Does the `commit` test run? |
|---|---|
| a comment, a `[group]`, or a description, anywhere | no |
| a command in an unrelated recipe | no |
| a command in `commit`, or in a recipe it calls | yes |
| a variable `commit` uses, or `set shell` | yes |
| the same edits, made in a file the `justfile` imports | the same answers |
| `commit` deleted or renamed | yes, so that the test fails now and not later |

A declaration can only leave work out when the comparison is certain. In each
of these cases the test runs for any edit of the file, as if it were not
declared:

- the file does not parse, or a recipe makes a call that cannot be followed,
  such as `just {{ name }}`;
- the plan has no base commit to compare with;
- the declaration no longer matches the repository: the file, binary, or
  recipe is gone. A test name that is gone runs its whole binary. A test that
  only a macro writes is not visible by name either, so it runs its binary, or
  [every L1 test of the package](#how-the-tests-that-read-a-file-are-found)
  when the binary may hold none.

If Git cannot supply the files of one of the two commits, the test runs too,
and that plan is not shared with other runs.

A test that searches the file as text, for example for an outdated phrase, must
**not** be declared: a comment can break it. `justfile_carries_no_stale_kache_policy_text`
is such a test. Leave it undeclared and any edit runs it.

The tests of the shared recipes live together in
`tools/test-toolkit/tests/just_recipes/main.rs`. They read a recipe with
`just --dump --dump-format json` and never as raw text, so a flag in a comment
or in another recipe cannot satisfy an assertion about this one. Add a new test
of a recipe's text there, with its declaration. Keep a test that also reads a
workflow, a sidecar, or Rust source, or that executes the recipe, in the package
that owns that behavior.

A malformed entry (an unknown field, an empty `recipes`, a repeated entry)
refuses the plan with the entry named. An audit in the planner's own tests
(`every_declared_recipe_reader_is_current_and_comparable`) fails when an entry
has gone stale or cannot be compared.

#### Just files that start a package's whole suite

Two Just files run suites that belong to a package, so a change to one starts
that package's full work. The same comparison applies, and only what the
suite's own recipes do counts:

| Changed file | Recipes that count | Starts |
|---|---|---|
| `just/distribution.just` | `distribution-test` | all of `repo-deps` |
| `tools/test-audit/justfile` | `test`, `typecheck` | all of `test-toolkit` |

Rewording a recipe's description in either file starts nothing. The plan says so
on stderr:

```text
just/distribution.just changed, but not what `distribution-test` runs, so it selects no owner
```

### A worked example

One recorded pull request changed 122 files: tests in four packages, about fifty
Just files, prompts, documents, and the helper script `scripts/sync-recipe.sh`.
No library or program that ships changed. Its plan has 21 cells:

| Change | What it plans |
|---|---|
| one test in `claudine-gen` | that one test on Linux and macOS, and Clippy |
| tests in `claudine` and `darkmatter` | the L1 binaries they are in, on both systems, and Clippy; no compile check and no browser tests |
| a helper module every test of `claudine-cli` includes | all of its L1 and L2 tests, and Clippy |
| `scripts/sync-recipe.sh` | its syntax check, `bash -n`, and nothing else of `repo-deps` |
| comments and groups in `just/distribution.just`, help text in `tools/test-audit/justfile` | nothing |
| Just files and documents that tests read | those tests, in one Linux cell for each of five packages |
| paths the archive guard watches | that guard alone |

Before test code, scripts, and recipes were told apart, the same change planned
29 executing cells. The other eight compiled or tested code the change could not
affect. You can plan it again on your checkout, in about a minute:

```sh
just example-replay    # from ci-planner/
```

## How a narrowed cell runs and is checked

The producer of a cell hands its selection to the tier's recipe (`_test`,
`_test_l2`, or `_test_browser` in `just/devops.just`) in two variables:

| Variable | Holds | Used for |
|---|---|---|
| `BISCUIT_TEST_NARROW` | the cell's `test_filter` | selecting the tests |
| `BISCUIT_TEST_SELECTORS` | the cell's `selectors`, as JSON | recording in the test listing what was asked for |

The recipe intersects the filter with the tier's own selection, so it can only
narrow, never widen: an L2 cell's filter can never pull in an L1 test. It runs
with `--no-tests=fail`, so a filter that matches nothing fails instead of
passing having run nothing.

That alone would miss a partly stale filter. Suppose a filter names two tests
and one of them was renamed. nextest runs the other and passes. So the
completion check (`scripts/ci/completion.py`) looks up **every selector** in
the listing the recipe wrote before the run, and fails the cell when one of
them names a test that is not there:

```text
completion-selector-unmatched: the plan selected sniff-cli::l2::level2_table_widths or a case of it and the listing
selects no such test; the tests that did match do not stand in for it
```

`just ci-local` and the pre-push hook ask the same question before they start a
narrowed cell. A stale selector fails the gate and the cell is not run, so no
partial pass can be recorded.

A selected test marked `#[ignore]` fails the same way, because it would be
listed and never run. The check accepts exactly the plan's own narrowing and
nothing else.

An L2 cell must also prove that the terminal programs it needs were really
used. A narrowed L2 cell has to prove only the ones its selected tests asked
for, since the tests that use the others were not selected.

### What the run's report shows

The run's report has a section **Work narrowed for this change**. It lists
each narrowed cell with its kind, the tests it ran, and the planner's reason,
and each tier the planner left out entirely, which has no cell and so no result
row of its own. A cell that both kinds of change narrowed gives both reasons. A
row lists ten tests and counts the rest; the complete list is the cell's
`selectors` in `resolved-plan.json`, which the run uploads as its resolved-plan
artifact:

| cell | what ran | affected tests | why |
|---|---|---|---|
| `sniff-cli/macos-latest/L2` | `test-code`: only the tests that use changed test code | `sniff-cli::l2` `level2_help_renders` | tests of sniff-cli::l2 use \`render_help\` (sniff/cli/tests/l2/help.rs:12) |
| `biscuit-icon-cli/ubuntu-latest/L1` | `test-input`: only the tests that read a changed file | `biscuit-icon-cli::cli` `recipes::install` | test input biscuit-icon/justfile changed; runs only the 1 test unit(s) of biscuit-icon-cli that read it |
| `sniff-cli/macos-latest/browser` | left out: no test, build, or lint work was scheduled | none | no changed test code reaches the browser tier |

Each area's own audit prints the same section for its packages. The section is
absent when nothing was narrowed. A tier that a change makes run in full is not
narrowed, so it has no row. The plan's reason for its package says what widened
it: `only test code of alpha changed; runs all of L2, because …`. The scope
job's summary shows that reason under **Packages**.

## When a local run stands in for CI

Developers push through a pre-push hook that plans the same way CI does, runs
the cells for their own machine, and publishes the results as a **receipt** (a
Git note). CI then skips any cell a qualifying receipt already proves.

The general rule is that a receipt only counts for its own operating system: a
macOS run never stands in for Linux. **Narrowed `test-input` cells are the one
exception.** Such a cell run on any machine satisfies the planned
`ubuntu-latest` cell, if and only if:

1. the receipt's cell carries the **identical** `test_filter`,
2. for the same reason (`filter_kind`), and
3. the receipt was recorded on the head's **exact** file tree.

A `test-code` cell keeps the general rule: conditions 1 to 3 hold for it too,
and the run must also come from the cell's own environment. For WSL2 that
means a test archive built elsewhere and unpacked there, for either kind.

| The plan asks for | The run was | Satisfied? |
|---|---|---|
| `test-input`, Linux L1, filter F | macOS L1, `test-input`, F, same tree | yes |
| `test-input`, Linux L1, filter F | macOS L1, `test-code`, F, same tree | no: another reason |
| `test-code`, macOS L2, filter F | macOS L2, `test-code`, F, same tree | yes |
| `test-code`, macOS L2, filter F | Linux L2, `test-code`, F, same tree | no: another environment |
| any narrowed cell | the whole tier | no: another selection |
| a whole tier, or a compile check | any narrowed run | no: a part never becomes the whole |

A receipt written before `filter_kind` existed carries none and is read as
`test-input`, the only reason there was.

The exact tree matters because an ordinary receipt may be reused on a
later commit when the package's compiled inputs are unchanged. A document is
not a compiled input, so that equivalence would vouch for a run against the
old wording. Only the exact tree counts.

The receipt stays honest about where it ran: its evidence names the host's
notes ref (for example `refs/notes/ci-local/macos-latest`), and the report says
"narrowed, on macos-latest". A narrowed receipt never stands in for any
machine's whole test suite.

When a machine's own plan already has a cell for that package and tier, that
cell decides what the machine ran: a macOS host with a macOS L1 cell runs and
records *its* selection, and the Linux cell is left to CI. The pre-push hook
runs the Linux `test-input` tests only where the host has no such cell. It
prints them as

```text
run    darkmatter/L1  (for ubuntu-latest)  (only the tests that read a changed file)
```

Browser cells never run in the hook, narrowed or not. If no qualifying receipt exists — the push skipped
the hook, or the tree differs — CI runs the cell on Linux as usual.

### Why this is safe without classifying tests

Whether a *test* behaves identically on every OS cannot be decided reliably
from its code, and a hand-maintained "OS-independent" marker would drift. So
the exception is justified by the *change*, which the planner knows exactly: a
`test-input` cell exists only when none of the package's source changed. The test
code is therefore the same code that last passed on every OS; the only new
input is the content of the file it reads, and whether that content satisfies
the test does not depend on the OS.

The remaining risk is new content that drives an OS-specific branch
differently — say, a fixture that gains a Windows-style path. That risk is the
same one the repository already accepts for Windows and WSL2, which are tested
after merge: the post-merge run on `main` runs the full L1 of every package
whose source changed on native Windows and WSL2, so a narrowed cell's test
reaches those environments the next time its package's source changes. Linux
and macOS run the full L1 of every package whose shipped code a change selects
on its pull request.

A declared `source-inputs` file weakens the argument: a script can branch on
the operating system itself, so a narrowed run on macOS does not show what the
changed script does on Linux. The same exception applies anyway, and the same
post-merge run is the backstop. The script's owning package is also selected by
the change, on every environment the event schedules, unless the script is a
[registered maintenance script](#registered-maintenance-scripts), whose
registered checks take the owner's place.

## Cost

Measured on the same history, the rule adds about 49 narrowed cells per 62
merges (roughly seven a week). Each one's cost is dominated by compiling the
package's tests: about 7–10 runner-minutes for the CI-tooling package that
accounts for most of them, and 10–12 for the largest library. That is 50–80
runner-minutes a week before local receipts are counted; every push that goes
through the hook satisfies its cells locally and costs CI nothing. Planning
takes 1.3–1.7 s longer when a non-source file changed.

For comparison, treating Markdown as source would have cost 25–30
runner-minutes per documentation edit, README typos included.

## For test authors

If your test reads a repository file, write the path in one of the forms
above, or the file's next edit will not run your test. `include_str!` is
worth considering where it fits: it also turns a missing file into a compile
error. Details for agents working in this repository are in the `rust-testing`
skill.

## Limits

- Python and TypeScript test suites are not indexed.
- A test that opens another package's *source* file while it runs is selected
  only when its package declares that file in `source-inputs`.
- A file a build script opens while it runs (`fs::read("table.txt")`) is not
  known to be source. A change to it runs the tests that name it, or the
  directory it is in, and not the package's ordinary work. A file the build
  script embeds with `include_str!` is known.
- An include of shipped code whose whole path is computed names no file. The
  planner reports it on stderr and selects nothing for it.
- A path named inside a shared helper module (`tests/common/…`) schedules
  every L1 test in every binary that includes the module. Spell the path in
  the one binary that needs it, as the kache suites' `repo_inputs()` do.
- A narrowed cell still compiles the package's whole test archive; only the
  test run is narrowed.

## Registered maintenance scripts

A test-input reader adds tests to a change that would otherwise select nothing.
A maintenance registration does the opposite: it takes work away from a change
that would otherwise select too much, and puts the checks that actually
exercise the changed file in its place.

The case it was built for is `scripts/sweep.sh`, the Bash script that trims
Cargo target directories. It lives in `scripts/`, the directory of `repo-deps`,
the package that also owns CI's own tooling. As a `.sh` file inside that
directory it was `repo-deps` source, so every edit to it selected `repo-deps`'
Clippy, its whole Rust L1 suite on Linux and macOS, an archive build per
environment, and 28 Python suites on Linux. None of that work runs the script.
Now that the script is registered, a change to it plans only the script's Bash
checks:

| Change | Pull request | Push to `main` |
|---|---|---|
| `scripts/sweep.sh` alone | 3 cells, no build: `bash -n` on `ubuntu-latest`; every registered fixture case on `ubuntu-latest` and `macos-latest` | 4 cells, no build: the same plus those cases on `wsl2-ubuntu` |

A pull request that changed `scripts/sweep.sh`, the root `justfile`, and two
documents shows the difference on a mixed change. Before the registration it
planned 5 executing cells and 4 builds, including `repo-deps`' full Clippy and
L1 and the 28 Python suites. With it, the plan is still 5 cells but 3 builds:
`repo-deps`' lint is `bash -n` alone, its macOS L1 runs the Bash cases with no
build, and its Linux L1 runs the Bash cases beside the one narrowed test binary
that reads the `justfile`.

### Register a script's checks

A registration is a Rust constant compiled into the planner, one file per
script under `ci-planner/lib/src/maintenance/`, listed in `SUITES` in
`ci-planner/lib/src/maintenance.rs`. The sweep's registration, shortened:

```rust
pub const SWEEP: MaintenanceSuite = MaintenanceSuite {
    name: "sweep",
    owner: "repo-deps",
    record_path: "ci-planner/lib/src/maintenance/sweep.rs",
    scripts: &["scripts/sweep.sh", "scripts/sweep-tests.sh", "scripts/sweep-report.py", /* … */],
    supporting: &["scripts/ci/companion_suites.py", "scripts/ci/completion.py", /* … */],
    gates: &[
        MaintenanceGate { gate: "lint", recipe: "bash -n scripts/sweep.sh",
                          environments: &["ubuntu-latest"], cases: &[] },
        MaintenanceGate { gate: "L1", recipe: "bash scripts/sweep-tests.sh",
                          environments: &["ubuntu-latest", "macos-latest", "wsl2-ubuntu"],
                          cases: CASES }, // the exact case IDs `sweep-tests.sh` runs
    ],
};
```

The owning package then claims it by name in its own manifest. The
registration is in force only while that claim exists:

```toml
# scripts/Cargo.toml
[package.metadata.ci.tests]
companion-suites = ["artifact-publisher", "distribution", "sweep", "…"]
```

| Field | What it decides |
|---|---|
| `owner` | the package whose cells carry the checks |
| `scripts` | the files the registration covers. A change to one selects the checks, and the file stops being its directory owner's source |
| `record_path` | the registration's own source file. A change to it selects the checks too, and it keeps its ordinary ownership (it is planner source) |
| `supporting` | files a result is bound to without selecting the checks: the claim, the shared runner and completion check, and the workflows and recipes that run the checks. Each keeps its ordinary ownership |
| `gates` | at most one `lint` and one `L1` gate. A lint gate is one command with no cases, such as a syntax check. An L1 gate lists exact case IDs and runs `<recipe> <case>` once per case |
| `environments` | where a gate may run, before the event schedule is applied. The sweep registers no `windows-latest`: native Windows runs a separate PowerShell sweep |

An L1 gate's runner takes one case ID, runs that case alone, and exits 0 only
when it passed; `scripts/sweep-tests.sh` exits 2 for an unknown case. Each
case is its own process, so one case's result can never stand in for another's.

Not every script needs both gates. `scripts/sync-recipe.sh`, which copies a
recipe into several Just files, has no tests, so its registration
(`sync_recipe.rs`) holds one lint gate, `bash -n scripts/sync-recipe.sh` on
`ubuntu-latest`. A change to that script alone plans one cell and no build.

A registration's shape is checked before any plan runs: a path claimed by two
registrations, an unknown or repeated environment, a lint gate with cases, an
L1 gate with none, or a path that is not one canonical repository-relative
spelling is a defect.

Each registration must also be claimed exactly once, by the package it names
as its owner. When a checkout carries the registration's record file (or any
package claims it), a missing claim, a claim by another package, or a second
claim refuses every plan of that checkout. The refusal names the suite and
the packages involved, and no plan is written:

```text
the suite registrations are not claimed as registered: maintenance suite
'sweep' is registered to 'repo-deps' but no package declares it, so nothing
schedules it; claim each one exactly once, in its owner's
[package.metadata.ci.tests] companion-suites
```

A checkout with neither the record file nor a claim predates the
registration, such as an older commit being replanned. There the registration
does not apply, and its script keeps its ordinary directory ownership.

The same check covers every ordinary companion suite in
`ci-planner/lib/src/tables/suite_registry.json`, such as the planner's Python
suites or `archive-path-guard`, before any plan is made. A companion suite
applies when some package claims it, or when its owner is a member of the
checkout; it must then be claimed exactly once, by its owner. A checkout
without the owner and without a claim (a partial checkout) does not judge it.
For example, if `test-toolkit` claimed a suite registered to `repo-deps`, or
both claimed it, or `repo-deps` dropped its claim, every plan is refused
with a message naming the suite and the packages, instead of attaching the
suite to the wrong cells, running it twice, or silently never running it.

### What a change selects

Triggers are exact paths. Editing one of the registration's `scripts` (such as
`scripts/sweep.sh`) or `ci-planner/lib/src/maintenance/sweep.rs` selects the
sweep checks; editing any other file in `scripts/` does not. The old path of a rename counts, so
moving `scripts/sweep.sh` away selects the checks as well.

| Changed | `repo-deps` work planned |
|---|---|
| only a trigger | checks-only cells: the lint gate and the L1 gate on each registered environment the event schedules |
| `repo-deps` Rust source, with or without a trigger | its full lint and L1, with the Bash checks attached to the same cells |
| a file another rule selects `repo-deps` for (for example `.github/workflows/_package-ci.yml`) | the same as Rust source: the owner's ordinary cells always carry every suite it claims |
| a document a `repo-deps` test reads, plus a trigger | one Linux L1 cell that runs both the narrowed tests and the Bash cases |

A **checks-only** cell (`companions_only: true` in the plan) runs the attached
checks and nothing else: no build, no Clippy, no nextest, no target kinds. There
is still one cell per `{package, environment, gate}`. When a narrowed reader and
the checks land on the same key, the reader's filter and build join the
checks-only cell rather than adding a second cell.

The event schedule still decides environments. A pull request plans
`ubuntu-latest` and `macos-latest`, so the sweep's WSL2 cases wait for the push
to `main`, which plans Linux, Windows, and WSL2; native Windows never gets a sweep
cell. When the owner's Cargo tests stand under a governed capability gap on an
environment, as `repo-deps`' do on WSL2, its L1 cell there becomes checks-only
and carries `cargo_gap`: the Cargo half is an accepted gap and the Bash cases
still run.

Test readers are unaffected. A test that reads a registered script, directly or
through `source-inputs`, is still selected by the rules above.

### Deleting or renaming a registered script

Every input a registration in force binds — its scripts, its record, and its
supporting files — must be a file in the snapshot being planned. If one is
missing, the planner refuses the plan, and every plan over that snapshot,
naming the path:

```text
the maintenance registrations do not match this snapshot: maintenance suite 'sweep' requires
scripts/sweep.sh, which is not a file in this snapshot; update the registration in
ci-planner/lib/src/maintenance/sweep.rs with the file it covers
```

A deletion can therefore never quietly select nothing. To rename a script,
change its path in the registration in the same commit. To retire one, remove
the registration from `SUITES` and the owner's claim together.

### How results are checked

The checks run through the same runner as other companion suites,
`scripts/ci/companion_suites.py`, with `--stage` pointing at the cell's report
directory (`<stage>`). For each cell it writes two files under
`<stage>/companions/<gate>/<package>/`:

1. `companions-expected.json`, before anything runs: the cell, each attached
   check's identity and recipe, and for L1 the exact cases it must report.
2. `companions.json`, after the run: one result per planned case.

The completion check (`scripts/ci/completion.py`) passes the cell only when
the results name the planned cell and check, list exactly the planned cases,
and every case is `pass`. A missing file, a missing, extra, skipped, or failed
case, or inconsistent counts leaves no completion record, so the cell fails.
A checks-only cell needs no nextest listing; a cell that also runs Rust tests
needs both. The completion record cites
`companions/<gate>/<package>/companions.json` as its report.

Locally, `just ci-local` and the pre-push hook run the checks planned for the
host's environment in every plan-driven run, list the other environments'
cells as outstanding, and fail when a check fails or leaves no result. Hosted,
a checks-only row in `_package-ci.yml` or `_wsl-ci.yml` installs no Rust
toolchain and runs only the Bash checks.

### How evidence for the checks is reused

A Bash-case result proves only the environment it ran in. That is the
ordinary rule for receipts, and it is deliberately stricter than the
[narrowed test-input exception](#when-a-local-run-stands-in-for-ci): what the
sweep does depends on the host's Bash and its real `find`, `awk`, and `rm`, and
that is the very thing its cases on macOS, Linux, and WSL2 exist to prove. A WSL2 Bash
run therefore proves the WSL2 cell and nothing else.

| | Narrowed test-input cell | Maintenance check |
|---|---|---|
| Which host's run counts | any host's | only a run in the cell's own environment |
| Bound to | the exact file tree and the identical `test_filter` | the content of the check's bound inputs (scripts, record, supporting files) and the registration; a merged narrowed cell also needs the exact tree and filter |
| Reused on a later commit | no | yes, while none of the bound inputs changed |
| Never stands in for | the package's whole L1 suite | any Cargo work: a checks-only result compiles nothing, so it never satisfies a `check` cell or a plain L1 |

A checks-only lint cell, such as the sweep's `bash -n`, always executes when
it is scheduled. The full verifier rules and reason codes are in
[maintenance cells](../../evidence-client/docs/qualification.md#maintenance-cells).

## Where the pieces live

| Piece | File |
|---|---|
| The index | `ci-planner/lib/src/inputs/scan.rs` |
| Tests that a macro may write | `ci-planner/lib/src/inputs/written.rs` |
| Selection | `select_test_inputs`, `test_input_only_cells`, `cell_evidence` in `ci-planner/lib/src/selection/cells.rs` |
| Declared source inputs | `source-inputs` in `[package.metadata.ci.tests]`; `validate_source_inputs` in `ci-planner/lib/src/policy/package.rs`, `test_input_references` in `ci-planner/lib/src/inputs.rs` |
| Declared recipes | `just-recipes` in `[package.metadata.ci.tests]`; `validate_just_recipes` in `ci-planner/lib/src/policy/package.rs`, the comparison in `ci-planner/lib/src/inputs/recipes.rs`, what a recipe runs in `evidence-client/lib/src/git_inputs/just/` ([details](../../evidence-client/docs/input-routes.md#what-a-recipe-runs)) |
| Just files that start a suite | `SUITE_OWNER_RECIPES` in `ci-planner/lib/src/tables.rs` |
| The worked example | `ci-planner/tests/fixtures/example/`, replayed by `just example-replay` in `ci-planner/` |
| Which targets compile a file | `file_use` in `evidence-client/lib/src/git_inputs/routes/index.rs` ([details](../../evidence-client/docs/input-routes.md)) |
| Which tests use an edit | `tree-hugger/lib/src/blast_radius/snapshot.rs` ([details](../../tree-hugger/docs/blast-radius.md#analyzing-two-committed-revisions)) |
| Selection from test code | `ci-planner/lib/src/selection/changes.rs` (test-only or not) and `test_code.rs` (which tests), wired in `scope.rs` |
| Rename sources | `scripts/ci/diff_scope.py` (`--renamed-from`) |
| Narrowing in the test run | `_tier_filter`, `_test`, `_test_l2`, `_test_browser`, and `_expected_manifest` in `just/devops.just` |
| What a hosted job is handed | `scripts/ci/cell_contract.py` (`test_filter`, `filter_kind`, `selectors`) |
| Local runs | `just/ci-local.just`; what the hook records, `scripts/ci-push/capture.rs` |
| Completion check | `without_narrowing` and `selector_problems` in `scripts/ci/completion.py` |
| Report section | `render_partial_coverage` in `scripts/ci-rollup.rs` |
| Receipts and verification | `record_cells`, `_resolve` in `scripts/ci/local_evidence.py`; `evidence-client/lib/src/contracts/test_filter.rs` |
| Field contracts | `.github/ci/schemas/README.md` (`test_filter`, `filter_kind`, `selectors`) |
| Frozen planner cases | `ci-planner/tests/fixtures/reference/` (see [What the planner decides](../topics/ci-cd.md#what-the-planner-decides)) |
| Maintenance registrations | `ci-planner/lib/src/maintenance.rs` (types, triggers, snapshot check), one file per script under `ci-planner/lib/src/maintenance/` |
| Maintenance selection | `maintenance_only_selection` in `ci-planner/lib/src/selection/cells.rs`, wired in `ci-planner/lib/src/selection/scope.rs` |
| Maintenance runner and results | `--stage` in `scripts/ci/companion_suites.py`; `maintenance_problems` in `scripts/ci/completion.py`; `run_maintenance` in `just/ci-local.just` |
| Maintenance evidence | `evidence-client/lib/src/qualification/maintenance.rs` |

`scripts/ci/diff_scope.py` stays only for the NUL argument file of
`just ci-local`'s worktree previews.
