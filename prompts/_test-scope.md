## Test Scope

Test the **blast radius** of your change: the tests that can be affected by it. Work outward through the brackets below, on this host only. Each bracket is a wider set of tests than the one before. Iterate inside a bracket until it is all green, and only then extend to the next. Other operating systems come after the last bracket (see "OS Testing").

A small inner bracket gives fast iterations while the change is still moving; the wider brackets confirm it once the core holds.

### Bracket 1: the changed symbols, within their package

- from the repository root, run `claudine blast-radius select-tests --base <ref>` (`<ref>` is the commit your work started from; `head` when the work is uncommitted). It finds the tests your changed declarations reach in their own packages, lists them against the current build with `just test-slice --list-json`, and prints a JSON slice plan; it runs no test
- run each filter in `areas` from its `launch_directory` exactly as printed: `just test-slice '<filter>' --expect-count=<expect_count>`. Iterate here until they pass
- **select fresh after every edit that can change the set**: a new or renamed test, a moved module, a changed signature. Never rerun a filter from an older plan; `--expect-count` makes a stale filter run nothing (exit 3) rather than something else, and that means select again, not drop the flag
- the plan applies **one budget of 200 tests to the whole change**, across every package area, and takes tests nearest first until it is full, so a parameterized test or a whole binary can be partly selected. `overflow` counts the reached tests it left out and `cutoff_rank` is the rank of the first one; bracket 2's full run covers them, so do not raise `BISCUIT_SLICE_MAX_TESTS` to fit them in
- `absent_selectors` (a reached test the build does not have) and `unavailable` (one that cannot be listed or named exactly) are not passes. Add the ones you can name to your slices by hand, together with the tests you know reach your change only by spawning a binary
- read the human report (`claudine blast-radius --base <ref>`) for what it could not decide: `needs_review` entries, `not runnable` tests, and limited coverage
- if `claudine` has no `blast-radius` command, fall back to `hug blast-radius --base <ref> --depth 2` in each package you changed: the bracket is the tests among the dependents it lists (include `name_only` ones; they are unproven, not ruled out), plus the tests you added or changed, run with `just test-slice '<filterset>'`
- if the bracket cannot be narrowed either way (the plan selects nothing for a change you know has dependents), skip to bracket 2 and say so in your report

### Bracket 2: the packages you changed, in full

- the first run of each package or area goes **to completion**: `just test --no-fail-fast`. Never cap it with `--max-fail`; one complete list costs one run, and a capped run hides the size of the job
- the report's bracket 2 may also hold **changed-input runs** (`changed_input`): tests in a package you did not change that read a file you changed (a fixture, a golden file, a template). Run those focused, with `just test-slice` and the filters the report gives, not the whole package; a `needs_review` changed-input run has no trusted filter, so find those tests by hand
- when it shows failures, group them by cause before fixing anything, and fix from that list. Verify fixes with `just test-slice`; rerun in full once the list is worked through, not once per batch of fixes
- where sub-agents share the work, split it so that no two edit the same file. `just test-slice` holds one lock for the whole host, so each sub-agent verifies its fixes in one slice at the end of its work, not after every edit

### Bracket 3: the packages that depend on them

Keep this bracket as small as you can show it to be; it is the most expensive one.

**Skip it** when the seam between your packages and their dependents did not change. The seam is what a dependent can observe:

- the exported signatures and types
- the output a dependent reads or compares: diagnostic codes and text, serialized shapes, CLI output, embedded templates and schemas

The seam is unchanged when no exported signature or type changed, and nothing exported was added or removed (run in each changed package, `hug blast-radius --base <ref> --exported --exclude-tests --no-dependents` with `--class signature`, and again with `--change added --change removed`, both report no changes), **and** no existing test of a package's public surface needed a new expected value. Say in your report that you skipped the bracket and on which evidence.

**Otherwise run it:**

- run the packages that _depend on_ the package(s) you changed, serially, package by package, so that you do not overload the CPU
- narrow each one to the tests that use the part of the seam that changed (a search for the changed symbols, codes, or output text in that package's tests). Run a whole dependent package only when you cannot narrow it, and never when it has more than 200 tests: evaluate which _specific_ tests actually use what you changed, and run only those
- handle failures as in bracket 2

State each bracket in your report: what was in it, how you arrived at it, and its result. Every bracket you ran must pass on this host before you test any other OS.

> **Note:** testing can be expensive. It is important to make sure your changes both work in isolation and don't cause unintended downstream effects, but it is worth the time to work out how to test downstream packages in a smart way rather than just "test everything". Testing everything results in CPU throttling and very long implementation cycles!
